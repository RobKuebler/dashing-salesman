//! The heuristic solve of asymmetric instances, on the matrix itself. There are two searches:
//!
//! - One never reverses a stretch of the tour, because that would change what every arc in it costs.
//! - The other is the one for symmetric instances, on the mean of both directions. It reverses stretches
//!   and pays for what that changes. It is better where the costs are nearly symmetric.
//!
//! [`Choice`] says which of them a matrix gets, and [`Ends`] how a path becomes a round trip for each.

use std::sync::atomic::AtomicBool;

use crate::assignment::assignment;
use crate::candidates::{Candidates, spread_out_arcs};
use crate::cheapest_arcs::CheapestArcs;
use crate::city_prices::{PriceRounds, SparseGraph, best_prices_from, center};
use crate::costs::{Costs, Matrix, Unrounded};
use crate::error::{Error, check_stop};
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::instance::EndpointMode;
use crate::lower_bound::add_all;
use crate::matrix_lower_bound::equalizing_prices;
use crate::random::Random;
use crate::search::{find_order, full_search, with_errors};
use crate::trip::order_cost;
use crate::watch::Watch;

/// How many arcs out of and into each city are candidates.
const PER_CITY: usize = 8;
/// How many price rounds there are, unless the time runs out.
const ROUNDS: usize = 300;
/// A detour of more mean edges than this must come from missing connections. Without any, the most
/// seen were about 20, with whole-number costs that are often 0.
const ABSURD_DETOUR: f64 = 30.0;

/// If the bound from the assignment problem is more than this below the value of the 1-tree, both searches
/// are tried. It is per city, in [units](Guide::unit) of how much the arcs of a city differ, because what
/// every tour has to pay raises both bounds alike and must not matter. If most cities have few connections,
/// there is no such unit, and both are always tried.
///
/// Where the costs are nearly symmetric, a cheapest assignment mostly goes back and forth between two
/// cities, so its bound is low. On generated instances with 20 to 200 cities, distances of any kind gave
/// 0.08 or more, and random costs at most 0.07.
const FAR_BELOW: f64 = 0.05;

/// A city has a large cost of its own, such as a service time, if the cheapest way into or out of each
/// city spreads more than this many [units](Guide::unit). Then the prices guide the search with reversals.
/// Elsewhere they made its tours a little worse on the stilt crane instance of the gate, so they do not.
/// They also guide it if most cities have few connections: the unit is the mean edge then, which grows
/// with what every tour has to pay, so this threshold says nothing.
const LARGE_CITY_COSTS: f64 = 10.0;

/// Finds a very good tour or path. Holds one copy of the matrix, which it rewrites for each search: more
/// numbers per arc would slow the searches down.
///
/// Paths need at least 6 cities, as in [`find_order`].
pub(crate) fn find_asymmetric_order(
    original: &Matrix<false>,
    endpoints: EndpointMode,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    if original.cities <= 2 {
        return Ok((0..original.cities).collect());
    }
    if endpoints == EndpointMode::RoundTrip {
        find_order_of::<false>(original, endpoints, threads, watch, seed)
    } else {
        find_order_of::<true>(original, endpoints, threads, watch, seed)
    }
}

/// `PATH` says whether `endpoints` stand for a path.
fn find_order_of<const PATH: bool>(
    original: &Matrix<false>,
    endpoints: EndpointMode,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let stop = watch.stop;
    let random = &mut Random(seed);
    let ends = Ends::new(original, endpoints);
    if watch.too_short_for_matrix(original.cities) {
        // A round trip needs no copy, which takes long too.
        let copy;
        let matrix = if PATH {
            copy = ends.merged(working_copy(original, &ends, Vec::new()));
            &copy
        } else {
            original
        };
        let order = search_cheapest_arcs(matrix, threads, watch, random)?;
        return Ok(ends.open_merged(order));
    }
    let merged = ends.merged(working_copy(original, &ends, Vec::new()));
    let (guide, both) = match Choice::new(original, &ends, &merged, watch)? {
        Choice::Symmetric { prices, equalizing } if PATH => {
            let ends = ends.told_apart();
            let prices = prices_for_path(&prices, &equalizing, &ends);
            let mut matrix = working_copy(original, &ends, merged.costs);
            add_prices(&mut matrix, &prices, stop)?;
            let costs = AveragedArcs::<PATH>::new(matrix, ends, stop)?;
            let start = start_both_ways(&costs, endpoints, &[], stop)?;
            let order = match Candidates::new(&costs, watch)? {
                Some(candidates) => search_both_ways(
                    start,
                    &costs,
                    endpoints,
                    &candidates,
                    threads,
                    watch,
                    random,
                )?,
                None => start,
            };
            return Ok(ends.open(order));
        }
        Choice::Symmetric { prices, .. } => {
            let costs = symmetric_with(merged, &prices, stop)?;
            return find_order(&costs, endpoints, threads, watch, seed);
        }
        Choice::WithoutReversals(guide) => (guide, false),
        Choice::Both(guide) => (guide, true),
    };
    let Guide {
        prices,
        unit,
        price_reversals,
        ..
    } = guide;
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let costs = PricedArcs::new(merged, prices.prices.clone(), unit, stop)?;
    let arcs = by_cost(&prices.cheapest);
    let start = greedy_edge_matching_after(&costs, EndpointMode::RoundTrip, &arcs, stop)?;
    if !both || watch.time_is_up()? {
        let order = search_one_way(start, &costs, &arcs, &candidates, threads, watch, random)?;
        return Ok(ends.open_merged(order));
    }

    let tenth = watch.tenth_for_two()?;
    let trial = &mut Watch::new(tenth.starting_now(), stop);
    let never_reversed = search_one_way(start, &costs, &arcs, &candidates, threads, trial, random)?;
    let Some(spread_out) = spread_out_arcs(&costs, watch)? else {
        return Ok(ends.open_merged(never_reversed));
    };
    let memory = costs.into_memory();
    let matrix = matrix_for_reversals(
        original,
        &ends,
        memory,
        &prices.prices,
        price_reversals,
        stop,
    )?;
    let costs = AveragedArcs::<PATH>::new(matrix, ends, stop)?;
    let arcs_of_both = prices.cheapest.arcs().map(|(_, arc)| arc).chain(spread_out);
    let known = ends.known_before_merging(arcs_of_both);
    let found = Candidates::among(&costs, &known, watch)?;
    drop(known);
    // Without any time left, the first tour has to do.
    let Some(candidates_both_ways) = found else {
        return Ok(ends.open_merged(never_reversed));
    };
    let edges = edges_of_real_cities(&costs, &candidates_both_ways);
    let start = start_both_ways(&costs, endpoints, &edges, stop)?;
    let trial = &mut Watch::new(tenth.starting_now(), stop);
    let reversed = search_both_ways(
        start,
        &costs,
        endpoints,
        &candidates_both_ways,
        threads,
        trial,
        random,
    )?;

    let cost = |order: &[usize]| order_cost(original, endpoints, order);
    let never_reversed_order = ends.open_merged(never_reversed.clone());
    let reversed_order = ends.open(reversed.clone());
    let (from_trial, in_the_end) = if cost(&reversed_order) < cost(&never_reversed_order) {
        let order = search_both_ways(
            reversed,
            &costs,
            endpoints,
            &candidates_both_ways,
            threads,
            watch,
            random,
        )?;
        (reversed_order, ends.open(order))
    } else {
        let matrix = ends.merged(working_copy(original, &ends, costs.into_memory()));
        let costs = PricedArcs::new(matrix, prices.prices, unit, stop)?;
        let order = search_one_way(
            never_reversed,
            &costs,
            &arcs,
            &candidates,
            threads,
            watch,
            random,
        )?;
        (never_reversed_order, ends.open_merged(order))
    };
    // The search first accepts worse tours again.
    Ok(if cost(&in_the_end) < cost(&from_trial) {
        in_the_end
    } else {
        from_trial
    })
}

/// How a path becomes a round trip, and back. A round trip stays as it is.
///
/// For the search with reversals, it is as in [`path`](crate::path): a dummy city stands for a free end,
/// and if the start is fixed, the arc into it is locked. Here, the dummy city is part of the matrix,
/// because prices can change what its arcs cost.
///
/// Without reversals there are no locks. Instead, the two cities of a locked edge become one, see
/// [`merged`](Self::merged). If the end is free, that is the same as a way back into the start that costs
/// nothing.
#[derive(Clone, Copy)]
pub(crate) struct Ends {
    /// The last city of the path, which can be a dummy city, and the start.
    pub(crate) locked: Option<[usize; 2]>,
    /// With the dummy cities, which have the highest numbers.
    cities: usize,
    real_cities: usize,
    /// The dearest arc that the path could use.
    largest: f64,
}

impl Ends {
    pub(crate) fn new(original: &Matrix<false>, endpoints: EndpointMode) -> Self {
        let cities = original.cities;
        let (locked, dummies) = match endpoints {
            EndpointMode::RoundTrip => (None, 0),
            EndpointMode::FixedStartAndEnd { start, end } => (Some([end, start]), 0),
            EndpointMode::FixedStart { start } => (Some([cities, start]), 1),
            EndpointMode::FreeEnds => (None, 1),
        };
        let mut ends = Self {
            locked,
            cities: cities + dummies,
            real_cities: cities,
            largest: original.largest,
        };
        if locked.is_some() {
            // If an arc that no path uses costs far more than all others, it must not make the search
            // ignore small gains.
            let rows = original.costs.chunks_exact(cities).enumerate();
            let used = rows.flat_map(|(from, row)| {
                let arcs = row.iter().enumerate();
                arcs.filter(move |&(to, _)| ends.can_use(from, to))
            });
            ends.largest = used.fold(0.0, |largest: f64, (_, &cost)| largest.max(cost));
        }
        ends
    }

    /// Whether a tour or path can go from the one real city to the other.
    fn can_use(&self, from: usize, to: usize) -> bool {
        let never =
            |[last, start]: [usize; 2]| from == last || to == start || [from, to] == [start, last];
        from != to && !self.locked.is_some_and(never)
    }

    /// Only used if one price per city makes the matrix symmetric, see [`prices_for_path`]. Otherwise the
    /// search without reversals is tried too, and it does see the direction.
    ///
    /// Has a dummy city for each end if both are free, with a locked edge from the one after the end to
    /// the one before the start. So the costs of beginning and of ending in a city can differ, although
    /// the search with reversals sees no direction in the mean costs.
    pub(crate) fn told_apart(self) -> Self {
        if self.locked.is_some() {
            return self;
        }
        let first = self.real_cities;
        Self {
            locked: Some([first + 1, first]),
            cities: first + 2,
            ..self
        }
    }

    /// Takes a [`working_copy`] and makes one city of the start and the last city, in place. It is left
    /// like the start and entered like the last city, so a tour through it is a path between the two.
    pub(crate) fn merged(&self, mut matrix: Matrix<false>) -> Matrix<false> {
        let Some([last, start]) = self.locked else {
            return matrix;
        };
        let cities = matrix.cities;
        for row in matrix.costs.chunks_exact_mut(cities) {
            row[start] = row[last];
        }
        // Takes out the row and the column of the last city.
        let mut kept = 0;
        for from in (0..cities).filter(|&from| from != last) {
            for columns in [0..last, last + 1..cities] {
                let arcs = from * cities + columns.start..from * cities + columns.end;
                matrix.costs.copy_within(arcs, kept);
                kept += columns.len();
            }
        }
        matrix.costs.truncate(kept);
        matrix.cities -= 1;
        matrix
    }

    /// Turns prices for the [merged](Self::merged) cities into those for a [`working_copy`]. Every path costs
    /// more by the same amount, because it only leaves the start and only enters the last city.
    pub(crate) fn prices_before_merging(&self, prices: &[f64]) -> Vec<f64> {
        let Some([last, start]) = self.locked else {
            return prices.to_vec();
        };
        let (leaving, entering) = prices.split_at(prices.len() / 2);
        let [mut leaving, mut entering] = [leaving.to_vec(), entering.to_vec()];
        // Never used.
        leaving.insert(last, 0.0);
        entering.insert(last, 0.0);
        entering.swap(last, start);
        leaving.append(&mut entering);
        leaving
    }

    /// The cities at the other end of each city's arcs. `arcs` are between [merged](Self::merged) cities, but the
    /// result is for those of a [`working_copy`].
    pub(crate) fn known_before_merging(
        &self,
        arcs: impl Iterator<Item = [u32; 2]>,
    ) -> Vec<Vec<u32>> {
        let mut known = vec![Vec::new(); self.cities];
        for [mut from, mut to] in arcs {
            if let Some([last, start]) = self.locked.map(|edge| edge.map(|city| city as u32)) {
                from += u32::from(from >= last);
                to += u32::from(to >= last);
                if to == start {
                    to = last;
                }
            }
            known[from as usize].push(to);
            known[to as usize].push(from);
        }
        for known in &mut known {
            known.sort_unstable();
            known.dedup();
        }
        known
    }

    /// Gives every arc that no path can use the cost of its way back. Then the mean of both is what the
    /// path pays, however dear the unused one was.
    fn replace_unused(&self, matrix: &mut Matrix<false>) {
        let Some([last, start]) = self.locked else {
            return;
        };
        let cities = matrix.cities;
        let costs = &mut matrix.costs;
        for city in 0..cities {
            costs[city * cities + start] = costs[start * cities + city];
            costs[last * cities + city] = costs[city * cities + last];
        }
        costs[start * cities + last] = 0.0;
        costs[last * cities + start] = 0.0;
    }

    /// Turns a tour into the path that it stands for.
    pub(crate) fn open(&self, mut order: Vec<usize>) -> Vec<usize> {
        let dummy = (self.cities > self.real_cities).then(|| self.cities - 1);
        if let Some(last) = self.locked.map(|[last, _]| last).or(dummy) {
            let place = order.iter().position(|&city| city == last);
            order.rotate_left(place.expect("a tour visits every city") + 1);
        }
        order.retain(|&city| city < self.real_cities);
        order
    }

    /// The same for a tour through the [merged](Self::merged) cities.
    pub(crate) fn open_merged(&self, mut order: Vec<usize>) -> Vec<usize> {
        if let Some([last, start]) = self.locked {
            for city in &mut order {
                *city += usize::from(*city >= last);
            }
            let place = order.iter().position(|&city| city == start);
            order.insert(place.expect("a tour visits every city"), last);
        }
        self.open(order)
    }
}

/// The starting tour of the search with reversals, which begins with the given edges. Dummy cities close the path.
fn start_both_ways<const PATH: bool>(
    costs: &AveragedArcs<PATH>,
    endpoints: EndpointMode,
    first: &[[u32; 2]],
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let mut order = greedy_edge_matching_after(costs, endpoints, first, stop)?;
    order.extend((costs.real_cities()..costs.cities()).rev());
    Ok(order)
}

/// The edges for the greedy tours. Those of dummy cities come later.
fn edges_of_real_cities<C: Costs>(costs: &C, candidates: &Candidates) -> Vec<[u32; 2]> {
    let real = |&city: &u32| (city as usize) < costs.real_cities();
    let mut edges = candidates.edges();
    edges.retain(|edge| edge.iter().all(real));
    edges
}

/// The [search](full_search) from the tour `start` on, with reversals.
fn search_both_ways<const PATH: bool>(
    start: Vec<usize>,
    costs: &AveragedArcs<PATH>,
    endpoints: EndpointMode,
    candidates: &Candidates,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let edges = edges_of_real_cities(costs, candidates);
    let new_start = |watch: &mut Watch, random: &mut Random| {
        start_both_ways(
            costs,
            endpoints,
            &with_errors(costs, &edges, random),
            watch.stop,
        )
    };
    full_search(costs, candidates, start, new_start, threads, watch, random)
}

/// All arcs among the cheapest ones, cheapest first.
fn by_cost(cheapest: &CheapestArcs) -> Vec<[u32; 2]> {
    let mut arcs: Vec<_> = cheapest.arcs().collect();
    arcs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    arcs.into_iter().map(|(_, arc)| arc).collect()
}

/// The search without reversals and without prices, for when there is no time to [find
/// them](Watch::too_short_for_matrix). Then it is far better than a first tour that no search improved.
fn search_cheapest_arcs(
    costs: &Matrix<false>,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let none = vec![0.0; costs.cities];
    let cheapest = CheapestArcs::new(costs, &none, &none, PER_CITY, watch.stop)?;
    let candidates = Candidates::from_arcs(&cheapest);
    let arcs = by_cost(&cheapest);
    let start = greedy_edge_matching_after(costs, EndpointMode::RoundTrip, &arcs, watch.stop)?;
    search_one_way(start, costs, &arcs, &candidates, threads, watch, random)
}

/// The [search](full_search) from the tour `start` on, without reversals. `arcs` are those for the greedy tours.
fn search_one_way<C: Costs>(
    start: Vec<usize>,
    costs: &C,
    arcs: &[[u32; 2]],
    candidates: &Candidates,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let new_start = |watch: &mut Watch, random: &mut Random| {
        let arcs = with_errors(costs, arcs, random);
        greedy_edge_matching_after(costs, EndpointMode::RoundTrip, &arcs, watch.stop)
    };
    full_search(costs, candidates, start, new_start, threads, watch, random)
}

/// Which searches a matrix gets.
pub(crate) enum Choice {
    /// The one with reversals, because one price per city makes the matrix symmetric.
    Symmetric {
        /// Those of the assignment problem.
        prices: Vec<f64>,
        /// Those that make the matrix symmetric.
        equalizing: Vec<f64>,
    },
    WithoutReversals(Guide),
    /// Both get a try, and the better one goes on.
    Both(Guide),
}

/// What guides both searches, and which of them run.
pub(crate) struct Guide {
    pub(crate) prices: GuidingPrices,
    /// How much the arcs of a city differ. For the choice, and for the temperature without reversals.
    pub(crate) unit: f64,
    /// Whether most cities have few connections. The unit is the mean edge then, which grows with what
    /// every tour has to pay.
    pub(crate) few_connections: bool,
    /// Whether the prices guide the search with reversals too, see [`LARGE_CITY_COSTS`].
    pub(crate) price_reversals: bool,
}

impl Choice {
    /// `costs` is the matrix for the search without reversals, with 3 cities or more. It only differs from
    /// the original one for paths.
    pub(crate) fn new(
        original: &Matrix<false>,
        ends: &Ends,
        costs: &Matrix<false>,
        watch: &mut Watch,
    ) -> Result<Self, Error> {
        if let Some(equalizing) = equalizing_prices(original, watch.stop)? {
            let prices = assignment(original, watch.stop)?.prices;
            return Ok(Self::Symmetric { prices, equalizing });
        }
        let (prices, bound) = GuidingPrices::of_assignment(costs, watch.stop)?;
        let (mut guide, value) = prices.improved(costs, watch)?;
        // Of the original: the cheap arcs of a path's dummy city would hide what a city costs.
        guide.price_reversals = guide.few_connections
            || city_cost_spread(original, ends) > LARGE_CITY_COSTS * guide.unit;
        let far_below = (value - bound) / costs.cities as f64 > FAR_BELOW * guide.unit;
        let try_both = far_below || guide.few_connections;
        // The search with reversals needs 4 cities.
        Ok(if try_both && costs.cities > 3 {
            Self::Both(guide)
        } else {
            Self::WithoutReversals(guide)
        })
    }
}

/// A copy of the matrix to work on, in the memory of an earlier one if there is any. It has the dummy
/// cities that the path needs, and always room for two.
pub(crate) fn working_copy(
    original: &Matrix<false>,
    ends: &Ends,
    mut memory: Vec<f64>,
) -> Matrix<false> {
    let cities = ends.cities;
    memory.clear();
    memory.reserve_exact((original.cities + 2).pow(2));
    if cities == original.cities {
        memory.extend_from_slice(&original.costs);
    } else {
        for row in original.costs.chunks_exact(original.cities) {
            memory.extend_from_slice(row);
            memory.resize(memory.len() + cities - original.cities, 0.0);
        }
        memory.resize(cities.pow(2), 0.0);
    }
    Matrix {
        costs: memory,
        cities,
        largest: ends.largest,
    }
}

/// Prices for leaving and entering each city, and the arcs that are cheapest with them.
pub(crate) struct GuidingPrices {
    /// First all for leaving, then all for entering.
    pub(crate) prices: Vec<f64>,
    pub(crate) cheapest: CheapestArcs,
}

impl GuidingPrices {
    pub(crate) fn new(
        costs: &Matrix<false>,
        prices: Vec<f64>,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        let (leaving, entering) = prices.split_at(costs.cities);
        let cheapest = CheapestArcs::new(costs, leaving, entering, PER_CITY, stop)?;
        Ok(Self { prices, cheapest })
    }

    /// Also returns the lower bound that the assignment problem gives.
    pub(crate) fn of_assignment(
        costs: &Matrix<false>,
        stop: &AtomicBool,
    ) -> Result<(Self, f64), Error> {
        let assignment = assignment(costs, stop)?;
        let bound = assignment.bound(false);
        let mut prices = assignment.prices;
        center(&mut prices);
        Ok((Self::new(costs, prices, stop)?, bound))
    }

    /// Improves the prices with 1-trees, and also returns the value of the best one.
    ///
    /// The unit for the temperature is how much dearer the fifth candidate of a city typically is than
    /// the first. If most cities have few connections, that is about 1e9, and the search would accept
    /// everything. The mean edge of the tree replaces it then.
    ///
    /// The rounds only know few arcs per city, and the prices can make others cheap. So the new prices
    /// only count if their tree is still better than the first one after adding the arcs that are
    /// cheapest now.
    pub(crate) fn improved(
        self,
        costs: &Matrix<false>,
        watch: &mut Watch,
    ) -> Result<(Guide, f64), Error> {
        watch.look()?;
        let began = watch.elapsed;
        let mut graph = SparseGraph::closed_for(EndpointMode::RoundTrip, costs.cities);
        graph = graph.with_directions();
        let arcs = self.cheapest.arcs().map(|(_, arc)| arc);
        add_all(&mut graph, costs, arcs.collect());

        watch.look()?;
        let before = watch.elapsed;
        let rounds = PriceRounds::starting_from(&mut graph, self.prices.clone());
        let mut value = rounds.tree.value;
        let step = graph.first_step(&rounds.prices, rounds.mean_edge);
        let best = best_prices_from(&mut graph, rounds, step, ROUNDS, [began, before], watch)?;
        let mut prices = self;
        // Otherwise no round helped, or there was no time for any.
        if best != prices.prices {
            let better = Self::new(costs, best, watch.stop)?;
            let mut arcs = better.cheapest.arcs().map(|(_, arc)| arc).collect();
            graph.remove_known(&mut arcs);
            add_all(&mut graph, costs, arcs);
            let better_value = graph.cheapest_tree(&better.prices).value;
            if better_value > value {
                (prices, value) = (better, better_value);
            }
        }
        // The graph holds all candidates by now.
        let detour = graph.typical_detour(&prices.prices);
        let smaller = graph.first_step(&prices.prices, value / costs.cities as f64);
        let few_connections = detour > ABSURD_DETOUR * smaller;
        let unit = if few_connections { smaller } else { detour };
        let guide = Guide {
            prices,
            unit,
            few_connections,
            price_reversals: false,
        };
        Ok((guide, value))
    }
}

/// The matrix of the search with reversals, in `memory`. `prices` are those for the merged cities. They
/// are only added if [the costs call for it](LARGE_CITY_COSTS): what every tour has to pay would hide the
/// distances from this search too.
pub(crate) fn matrix_for_reversals(
    original: &Matrix<false>,
    ends: &Ends,
    memory: Vec<f64>,
    prices: &[f64],
    price_them: bool,
    stop: &AtomicBool,
) -> Result<Matrix<false>, Error> {
    let mut matrix = working_copy(original, ends, memory);
    if price_them {
        add_prices(&mut matrix, &ends.prices_before_merging(prices), stop)?;
    }
    Ok(matrix)
}

/// The standard deviation of the cheapest way into each city, or out of each if that is larger. Only arcs
/// that `ends` can use count.
fn city_cost_spread(matrix: &Matrix<false>, ends: &Ends) -> f64 {
    let cities = matrix.cities;
    let mut into = vec![f64::INFINITY; cities];
    let mut out_of = vec![f64::INFINITY; cities];
    for (from, row) in matrix.costs.chunks_exact(cities).enumerate() {
        for (to, &cost) in row.iter().enumerate() {
            if ends.can_use(from, to) {
                into[to] = into[to].min(cost);
                out_of[from] = out_of[from].min(cost);
            }
        }
    }
    // The start of a path has no way into it, and its end none out of it.
    let deviation = |values: &[f64]| {
        let known = || values.iter().copied().filter(|v| v.is_finite());
        let count = known().count() as f64;
        let mean = known().sum::<f64>() / count;
        (known().map(|v| (v - mean) * (v - mean)).sum::<f64>() / count).sqrt()
    };
    deviation(&into).max(deviation(&out_of))
}

pub(crate) fn add_prices(
    matrix: &mut Matrix<false>,
    prices: &[f64],
    stop: &AtomicBool,
) -> Result<(), Error> {
    let (leaving, entering) = prices.split_at(matrix.cities);
    let rows = matrix.costs.chunks_exact_mut(matrix.cities);
    for (row, leaving) in rows.zip(leaving) {
        check_stop(stop)?;
        for (cost, entering) in row.iter_mut().zip(entering) {
            *cost += leaving + entering;
        }
    }
    let largest_price = prices.iter().fold(0.0, |a: f64, b| a.max(b.abs()));
    matrix.largest += 2.0 * largest_price;
    Ok(())
}

/// The mean of both directions, for a matrix that one price per city makes symmetric. Every tour costs
/// less by the same amount.
///
/// `prices` are those of the assignment problem. They take out most of what each city adds to all of
/// its edges, like a service time. If that is much more than the distances, the search would otherwise
/// have candidates that are cheap for every city, and a temperature at which it accepts everything.
fn symmetric_with(
    mut matrix: Matrix<false>,
    prices: &[f64],
    stop: &AtomicBool,
) -> Result<Matrix<true>, Error> {
    add_prices(&mut matrix, prices, stop)?;
    rewrite_pairs(&mut matrix, stop, |there, back| {
        let mean = there / 2.0 + back / 2.0;
        [mean, mean]
    })?;
    Ok(Matrix {
        costs: matrix.costs,
        cities: matrix.cities,
        largest: matrix.largest,
    })
}

/// Does for a path what [`symmetric_with`] does for a round trip, but returns the prices to add to a
/// [`working_copy`]. They make it symmetric, except for the way into and out of dummy cities.
///
/// Unlike in a round trip, the first city is never entered and the last one never left. So what each city
/// adds does not cancel out there, and the edges of the dummy cities have to hold it.
pub(crate) fn prices_for_path(prices: &[f64], equalizing: &[f64], ends: &Ends) -> Vec<f64> {
    let (leaving, entering) = prices.split_at(ends.real_cities);
    let shares = leaving.iter().zip(entering).map(|(a, b)| a / 2.0 + b / 2.0);
    let shares: Vec<_> = shares.collect();
    let with_shares =
        |prices: &[f64]| -> Vec<f64> { prices.iter().zip(&shares).map(|(a, b)| a + b).collect() };
    let (leaving, entering) = equalizing.split_at(ends.real_cities);
    let [mut leaving, mut entering] = [leaving, entering].map(with_shares);

    // The cheapest edge of a dummy city costs nothing, as without prices. None leads to a locked city.
    let cheapest = |prices: &[f64]| {
        let prices = prices.iter().enumerate();
        let free = prices.filter(|(city, _)| ends.locked.is_none_or(|edge| !edge.contains(city)));
        free.fold(f64::INFINITY, |lowest, (_, &price)| lowest.min(price))
    };
    let [enter_dummy, leave_dummy] = [-cheapest(&leaving), -cheapest(&entering)];
    leaving.resize(ends.cities, leave_dummy);
    entering.resize(ends.cities, enter_dummy);
    if let Some([last, start]) = ends.locked {
        // Never used. However large, they must not count as the size of the costs.
        (leaving[last], entering[start]) = (0.0, 0.0);
    }
    leaving.append(&mut entering);
    leaving
}

/// Replaces the costs from `a` to `b` and from `b` to `a` for all `a` below `b`.
fn rewrite_pairs(
    matrix: &mut Matrix<false>,
    stop: &AtomicBool,
    new: impl Fn(f64, f64) -> [f64; 2],
) -> Result<(), Error> {
    /// Goes through the matrix in tiles of this size, because reading whole columns is slow.
    const TILE: usize = 64;
    let cities = matrix.cities;
    for rows in (0..cities).step_by(TILE) {
        check_stop(stop)?;
        for columns in (rows..cities).step_by(TILE) {
            for a in rows..cities.min(rows + TILE) {
                for b in columns.max(a + 1)..cities.min(columns + TILE) {
                    let (there, back) = (a * cities + b, b * cities + a);
                    [matrix.costs[there], matrix.costs[back]] =
                        new(matrix.costs[there], matrix.costs[back]);
                }
            }
        }
    }
    Ok(())
}

/// The mean cost of both directions, and how much they differ from it. For the search with reversals.
///
/// `PATH` says whether there can be a locked edge or a dummy city, so that round trips do not pay for
/// asking. What the edges of the dummy city cost is in the matrix, because prices change it.
pub(crate) struct AveragedArcs<const PATH: bool> {
    /// Holds the mean of cities `a` and `b` at row `a` and column `b` if `a` is below `b`, and otherwise
    /// what going from `b` to `a` costs more than that.
    matrix: Matrix<false>,
    ends: Ends,
}

impl<const PATH: bool> AveragedArcs<PATH> {
    /// `matrix` is a [`working_copy`] for the same `ends`. It may have prices.
    pub(crate) fn new(
        mut matrix: Matrix<false>,
        ends: Ends,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        ends.replace_unused(&mut matrix);
        // Halving first, because the sum of the largest costs there may be would overflow.
        rewrite_pairs(&mut matrix, stop, |there, back| {
            [there / 2.0 + back / 2.0, there / 2.0 - back / 2.0]
        })?;
        Ok(Self { matrix, ends })
    }

    /// The memory of the matrix, for the next [`working_copy`].
    pub(crate) fn into_memory(self) -> Vec<f64> {
        self.matrix.costs
    }
}

impl<const PATH: bool> Costs for AveragedArcs<PATH> {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = true;
    const SKEWED: bool = true;

    fn cities(&self) -> usize {
        self.matrix.cities
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        self.matrix.cost(from.min(to), from.max(to))
    }

    #[inline]
    fn skew(&self, from: usize, to: usize) -> f64 {
        let skew = self.matrix.cost(from.max(to), from.min(to));
        if from < to { skew } else { -skew }
    }

    fn largest(&self) -> f64 {
        self.matrix.largest
    }

    #[inline]
    fn locked_edge(&self) -> Option<[usize; 2]> {
        if PATH { self.ends.locked } else { None }
    }

    #[inline]
    fn dummy_city(&self) -> Option<usize> {
        let dummies = PATH && self.ends.cities > self.ends.real_cities;
        dummies.then(|| self.ends.cities - 1)
    }

    #[inline]
    fn real_cities(&self) -> usize {
        self.ends.real_cities
    }
}

/// An asymmetric matrix with the prices for leaving and entering in every cost. They may be negative.
/// Every tour costs more by the same amount.
pub(crate) struct PricedArcs {
    matrix: Matrix<false>,
    prices: Vec<f64>,
    unit: f64,
}

impl PricedArcs {
    pub(crate) fn new(
        mut matrix: Matrix<false>,
        prices: Vec<f64>,
        unit: f64,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        add_prices(&mut matrix, &prices, stop)?;
        Ok(Self {
            matrix,
            prices,
            unit,
        })
    }

    /// The memory of the matrix, for the next [`working_copy`].
    pub(crate) fn into_memory(self) -> Vec<f64> {
        self.matrix.costs
    }
}

impl Costs for PricedArcs {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = false;

    fn cities(&self) -> usize {
        self.matrix.cities
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        self.matrix.cost(from, to)
    }

    fn cost_without_prices(&self, from: usize, to: usize) -> f64 {
        self.cost(from, to) - (self.prices[from] + self.prices[self.matrix.cities + to])
    }

    fn largest(&self) -> f64 {
        self.matrix.largest
    }

    #[inline]
    fn temperature_unit(&self) -> Option<f64> {
        Some(self.unit)
    }
}
