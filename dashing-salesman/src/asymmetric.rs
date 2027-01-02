//! The heuristic solve of asymmetric instances, on the matrix itself. There are two searches:
//!
//! - One never reverses a stretch of the tour, because that would change what every arc in it costs.
//! - The other is the one for symmetric instances, on the mean of both directions. It reverses stretches
//!   and pays for what that changes. It is better where the costs are nearly symmetric.
//!
//! Both get a quick try, and only the better one is prepared well and goes on. [`Ends`] says how a path becomes
//! a round trip for each.

use std::sync::atomic::AtomicBool;

use crate::assignment::assignment_from;
use crate::candidates::{Candidates, arcs_to_sample};
use crate::cheapest_arcs::CheapestArcs;
use crate::city_prices::{PriceRounds, SparseGraph, best_prices_from, center, typical};
use crate::costs::{Costs, Matrix, Rows, Unrounded};
use crate::crossover::share_out;
use crate::error::Error;
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::instance::EndpointMode;
use crate::lower_bound::add_all;
use crate::random::Random;
use crate::search::{full_search, with_errors};
use crate::trip::order_cost;
use crate::watch::Watch;

/// How many arcs out of and into each city are candidates.
const PER_CITY: usize = 8;
/// How many arcs in each direction the first pass over the matrix finds. All later steps choose among them.
const KNOWN: usize = 2 * PER_CITY;
/// How many price rounds there are, unless the time runs out.
const ROUNDS: usize = 300;
/// A detour of more mean edges than this must come from missing connections. Without any, the most
/// seen were about 20, with whole-number costs that are often 0.
const ABSURD_DETOUR: f64 = 30.0;
/// The detour is how much dearer this one of the cheapest arcs of a city is than the first.
const FURTHER: usize = 5;

/// A city has a large cost of its own, such as a service time, if the cheapest way into or out of each
/// city spreads more than this many [units](GuidingPrices::unit). Then the prices guide the search with
/// reversals. Elsewhere they made its tours a little worse on the stilt crane instance of the gate, so they
/// do not. They also guide it if most cities have few connections: the unit is the mean edge then, which grows
/// with what every tour has to pay, so this threshold says nothing.
const LARGE_CITY_COSTS: f64 = 10.0;

/// Finds a very good tour or path. Both searches read the matrix of the instance, without a copy.
///
/// Paths need at least 6 cities, as in [`find_order`](crate::search::find_order).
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
    let merged = &MergedEnds::<PATH>::new(original, ends);
    let (quick, price_reversals) = GuidingPrices::quick(merged, threads, stop)?;

    let prices = if price_reversals {
        quick.prices.clone()
    } else {
        vec![0.0; quick.prices.len()]
    };
    let averaged = &AveragedArcs::<PATH>::new(original, ends, ends.prices_before_merging(&prices));

    // Both searches prepare at the same time, with half of the threads each.
    let before = watch.clone();
    let without_reversals = |threads: usize| {
        let better = quick.of_assignment(merged, threads, &before)?;
        let guide = better.map_or_else(|| quick.clone(), |(prices, _)| prices);
        let search = OneWay::new(merged, &guide);
        let start = search.first_tour(stop)?;
        Ok(Some(Prepared::WithoutReversals(guide, search, start)))
    };
    let with_reversals = |threads: usize| {
        // It needs 4 cities.
        if merged.cities() <= 3 {
            return Ok(None);
        }
        let priced = &PricedArcs::new(merged, prices.clone(), quick.unit);
        let sample = arcs_to_sample(priced, threads, stop)?;
        let cheapest = quick.cheapest.arcs().map(|(_, arc)| arc);
        let known = ends.known_before_merging(cheapest.chain(sample));
        let watch = &mut before.clone();
        let Some(candidates) = Candidates::among(averaged, &known, threads, watch)? else {
            return Ok(None);
        };
        let edges = edges_of_real_cities(averaged, &candidates);
        let start = start_both_ways(averaged, endpoints, &edges, stop)?;
        Ok(Some(Prepared::WithReversals(candidates, start)))
    };
    let prepared = share_out(&mut vec![(); threads.min(2)], 2, |(), job| {
        let threads = ((threads + job) / 2).max(1);
        if job == 0 {
            without_reversals(threads)
        } else {
            with_reversals(threads)
        }
    })?;

    // Then each gets a try, and the better one goes on.
    let cost = |order: &[usize]| order_cost(original, endpoints, order);
    let tenth = watch.tenth_for_two()?;
    let mut best: Option<(f64, Vec<usize>, Prepared<_>)> = None;
    for (_, mut search) in prepared {
        let (trial, random) = (
            &mut Watch::new(tenth.starting_now(), stop),
            &mut Random(seed),
        );
        let order = match &mut search {
            Prepared::WithoutReversals(_, search, order) => {
                *order = search.improved(std::mem::take(order), threads, trial, random)?;
                ends.open_merged(order.clone())
            }
            Prepared::WithReversals(candidates, order) => {
                let start = std::mem::take(order);
                *order = search_both_ways(
                    start, averaged, endpoints, candidates, threads, trial, random,
                )?;
                ends.open(order.clone())
            }
        };
        let cost = cost(&order);
        if best.as_ref().is_none_or(|&(least, ..)| cost < least) {
            best = Some((cost, order, search));
        }
    }
    let (_, at_first, best) = best.expect("the search without reversals is always there");
    if watch.time_is_up_now()? {
        return Ok(at_first);
    }
    let in_the_end = match best {
        Prepared::WithoutReversals(guide, _, order) => {
            let guide = guide.improved(merged, threads, watch)?;
            let search = OneWay::new(merged, &guide);
            ends.open_merged(search.improved(order, threads, watch, random)?)
        }
        Prepared::WithReversals(candidates, order) => ends.open(search_both_ways(
            order,
            averaged,
            endpoints,
            &candidates,
            threads,
            watch,
            random,
        )?),
    };
    // The search first accepts worse tours again.
    Ok(if cost(&in_the_end) < cost(&at_first) {
        in_the_end
    } else {
        at_first
    })
}

/// A search that can begin, with its tour and what it needs.
enum Prepared<'a, C> {
    WithoutReversals(GuidingPrices, OneWay<'a, C>, Vec<usize>),
    WithReversals(Candidates, Vec<usize>),
}

/// How a path becomes a round trip, and back. A round trip stays as it is.
///
/// For the search with reversals, it is as in [`path`](crate::path): a dummy city stands for a free end,
/// and if the start is fixed, the arc into it is locked.
///
/// Without reversals there are no locks. Instead, the two cities of a locked edge become one, see
/// [`MergedEnds`]. If the end is free, that is the same as a way back into the start that costs
/// nothing.
#[derive(Clone, Copy)]
pub(crate) struct Ends {
    /// The last city of the path, which can be a dummy city, and the start.
    pub(crate) locked: Option<[usize; 2]>,
    /// With the dummy city, which has the highest number.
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

    /// What going from one city to another costs. Ways to and from the dummy city are free.
    #[inline]
    fn cost_of(&self, original: &Matrix<false>, from: usize, to: usize) -> f64 {
        if from.max(to) < self.real_cities {
            original.cost(from, to)
        } else {
            0.0
        }
    }

    /// The cities that an arc between [merged](MergedEnds) cities leads from and to.
    #[inline]
    fn before_merging(&self, [from, to]: [usize; 2]) -> [usize; 2] {
        let Some([last, start]) = self.locked else {
            return [from, to];
        };
        let [from, to] = [from, to].map(|city| city + usize::from(city >= last));
        [from, if to == start { last } else { to }]
    }

    /// Turns prices for the [merged](MergedEnds) cities into those for [`AveragedArcs`]. Every path costs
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

    /// The cities at the other end of each city's arcs. `arcs` are between [merged](MergedEnds) cities, but the
    /// result is for those of [`AveragedArcs`].
    pub(crate) fn known_before_merging(
        &self,
        arcs: impl Iterator<Item = [u32; 2]>,
    ) -> Vec<Vec<u32>> {
        let mut known = vec![Vec::new(); self.cities];
        for arc in arcs {
            let [from, to] = self.before_merging(arc.map(|city| city as usize));
            known[from].push(to as u32);
            known[to].push(from as u32);
        }
        for known in &mut known {
            known.sort_unstable();
            known.dedup();
        }
        known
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

    /// The same for a tour through the [merged](MergedEnds) cities.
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

/// The starting tour of the search with reversals, which begins with the given edges. A dummy city closes the path.
fn start_both_ways<const PATH: bool>(
    costs: &AveragedArcs<PATH>,
    endpoints: EndpointMode,
    first: &[[u32; 2]],
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let mut order = greedy_edge_matching_after(costs, endpoints, first, stop)?;
    order.extend(costs.dummy_city());
    Ok(order)
}

/// The edges for the greedy tours. Those of a dummy city come later.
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
        let edges = with_errors(costs, &edges, random);
        start_both_ways(costs, endpoints, &edges, watch.stop)
    };
    full_search(costs, candidates, start, new_start, threads, watch, random)
}

/// All arcs among the cheapest ones, cheapest first.
fn by_cost(cheapest: &CheapestArcs) -> Vec<[u32; 2]> {
    let mut arcs: Vec<_> = cheapest.arcs().collect();
    arcs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    arcs.into_iter().map(|(_, arc)| arc).collect()
}

/// The search without reversals.
struct OneWay<'a, C> {
    costs: PricedArcs<'a, C>,
    candidates: Candidates,
    /// Those for the greedy tours.
    arcs: Vec<[u32; 2]>,
}

impl<'a, C: Costs> OneWay<'a, C> {
    fn new(costs: &'a C, guide: &GuidingPrices) -> Self {
        Self {
            costs: PricedArcs::new(costs, guide.prices.clone(), guide.unit),
            candidates: Candidates::from_arcs(&guide.cheapest),
            arcs: by_cost(&guide.cheapest),
        }
    }

    fn first_tour(&self, stop: &AtomicBool) -> Result<Vec<usize>, Error> {
        greedy_edge_matching_after(&self.costs, EndpointMode::RoundTrip, &self.arcs, stop)
    }

    /// The [search](full_search) from the tour `start` on.
    fn improved(
        &self,
        start: Vec<usize>,
        threads: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        let (costs, candidates) = (&self.costs, &self.candidates);
        let new_start = |watch: &mut Watch, random: &mut Random| {
            let arcs = with_errors(costs, &self.arcs, random);
            greedy_edge_matching_after(costs, EndpointMode::RoundTrip, &arcs, watch.stop)
        };
        full_search(costs, candidates, start, new_start, threads, watch, random)
    }
}

/// Prices for leaving and entering each city, and the arcs that are cheapest with them.
#[derive(Clone)]
pub(crate) struct GuidingPrices {
    /// First all for leaving, then all for entering.
    pub(crate) prices: Vec<f64>,
    pub(crate) cheapest: CheapestArcs,
    /// How much the arcs of a city differ. What temperatures are measured in.
    pub(crate) unit: f64,
}

impl GuidingPrices {
    /// Takes what the cheapest way into each city costs out of all costs, and then the cheapest way out of it.
    /// That is quick, and enough to compare the two searches. Also returns whether these prices should guide the
    /// search with reversals, see [`LARGE_CITY_COSTS`].
    ///
    /// Ways to and from a dummy city are free, and would hide what a city costs. So they do not count, and the
    /// cheapest of them cost nothing with the prices too.
    pub(crate) fn quick<const PATH: bool>(
        costs: &MergedEnds<PATH>,
        threads: usize,
        stop: &AtomicBool,
    ) -> Result<(Self, bool), Error> {
        let [leaves_dummy, enters_dummy] = costs.dummies();
        let mut into = costs.cheapest_into(leaves_dummy, threads, stop)?;
        if let Some(dummy) = enters_dummy {
            into[dummy] = f64::NEG_INFINITY;
        }
        let out_of = costs.cheapest_out_of(&into, threads, stop)?;
        if let Some(dummy) = enters_dummy {
            let others = (0..costs.cities()).filter(|&city| city != dummy);
            into[dummy] = -others.fold(f64::NEG_INFINITY, |most, city| most.max(out_of[city]));
        }
        let prices: Vec<_> = out_of.iter().chain(&into).map(|cost| -cost).collect();
        let (leaving, entering) = prices.split_at(costs.cities());
        let cheapest = CheapestArcs::new(costs, leaving, entering, KNOWN, threads, stop)?;
        let mut quick = Self {
            prices,
            cheapest,
            unit: 0.0,
        };

        let without = |mut values: Vec<f64>, dummy: Option<usize>| {
            dummy.map(|dummy| values.swap_remove(dummy));
            values
        };
        let (into, out_of) = (without(into, enters_dummy), without(out_of, leaves_dummy));
        let cheapest = &quick.cheapest;
        let detours = (cheapest.out_of.iter().chain(&cheapest.into))
            .map(|arcs| arcs[arcs.len().min(FURTHER) - 1].0 - arcs[0].0)
            .collect();
        let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
        let detour = typical(detours);
        let smaller = [detour, mean(&into) + mean(&out_of)].into_iter();
        let smaller = smaller.filter(|&size| size > 0.0).reduce(f64::min);
        let (unit, few_connections) = unit_of(detour, smaller.unwrap_or(0.0));
        let deviation = |values: &[f64]| {
            let middle = mean(values);
            let squares: Vec<_> = values.iter().map(|v| (v - middle).powi(2)).collect();
            mean(&squares).sqrt()
        };
        let spread = deviation(&into).max(deviation(&out_of));
        let price_reversals = few_connections || spread > LARGE_CITY_COSTS * unit;
        quick.unit = unit;
        Ok((quick, price_reversals))
    }

    pub(crate) fn new(
        costs: &impl Rows,
        prices: Vec<f64>,
        threads: usize,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        let (leaving, entering) = prices.split_at(costs.cities());
        let cheapest = CheapestArcs::new(costs, leaving, entering, PER_CITY, threads, stop)?;
        Ok(Self {
            prices,
            cheapest,
            unit: 0.0,
        })
    }

    /// The prices of the assignment problem, and the lower bound that it gives. Its solver begins with what these
    /// prices know. Returns `None` if the time is up first.
    pub(crate) fn of_assignment(
        &self,
        costs: &impl Rows,
        threads: usize,
        watch: &Watch,
    ) -> Result<Option<(Self, f64)>, Error> {
        let entering = self.prices[costs.cities()..].iter().map(|price| -price);
        let entering = entering.collect();
        let Some(assignment) =
            assignment_from(costs, &self.cheapest, entering, threads, watch.clone())?
        else {
            return Ok(None);
        };
        let bound = assignment.bound(false);
        let mut prices = assignment.prices;
        center(&mut prices);
        let mut better = Self::new(costs, prices, threads, watch.stop)?;
        better.unit = self.unit;
        Ok(Some((better, bound)))
    }

    /// Improves the prices with 1-trees.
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
        costs: &impl Rows,
        threads: usize,
        watch: &mut Watch,
    ) -> Result<Self, Error> {
        watch.look()?;
        let began = watch.elapsed;
        let mut graph = SparseGraph::closed_for(EndpointMode::RoundTrip, costs.cities());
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
            let better = Self::new(costs, best, threads, watch.stop)?;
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
        let smaller = graph.first_step(&prices.prices, value / costs.cities() as f64);
        let (unit, _) = unit_of(detour, smaller);
        Ok(Self { unit, ..prices })
    }
}

/// The unit for temperatures, and whether it is `smaller` because most cities have few connections. Then the
/// `detour` is about 1e9, and the search would accept everything.
fn unit_of(detour: f64, smaller: f64) -> (f64, bool) {
    let few_connections = detour > ABSURD_DETOUR * smaller;
    (
        if few_connections { smaller } else { detour },
        few_connections,
    )
}

/// The matrix for the search without reversals. The start of a path and its last city are one city here. It is
/// left like the start and entered like the last city, so a tour through it is a path between the two.
pub(crate) struct MergedEnds<'a, const PATH: bool> {
    original: &'a Matrix<false>,
    ends: Ends,
}

impl<'a, const PATH: bool> MergedEnds<'a, PATH> {
    pub(crate) fn new(original: &'a Matrix<false>, ends: Ends) -> Self {
        Self { original, ends }
    }

    /// The cities that are the dummy city of the path when a tour leaves them, and when it enters them. A start
    /// with a free end is one only when it is entered.
    fn dummies(&self) -> [Option<usize>; 2] {
        let dummy = self.ends.cities > self.ends.real_cities;
        match self.ends.locked {
            Some([_, start]) => [None, dummy.then_some(start)],
            None => [dummy.then_some(self.ends.real_cities); 2],
        }
    }
}

impl<const PATH: bool> Costs for MergedEnds<'_, PATH> {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = false;

    fn cities(&self) -> usize {
        self.ends.cities - usize::from(self.ends.locked.is_some())
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        if !PATH {
            return self.original.cost(from, to);
        }
        let [from, to] = self.ends.before_merging([from, to]);
        self.ends.cost_of(self.original, from, to)
    }

    fn largest(&self) -> f64 {
        self.ends.largest
    }
}

impl<const PATH: bool> Rows for MergedEnds<'_, PATH> {
    #[inline]
    fn row<'a>(&'a self, from: usize, space: &'a mut Vec<f64>) -> &'a [f64] {
        if !PATH {
            return self.original.row(from, space);
        }
        space.clear();
        space.extend((0..self.cities()).map(|to| self.cost(from, to)));
        space
    }
}

/// The mean cost of both directions, and how much they differ from it. For the search with reversals.
///
/// `PATH` says whether there can be a locked edge or a dummy city, so that round trips do not pay for
/// asking.
pub(crate) struct AveragedArcs<'a, const PATH: bool> {
    original: &'a Matrix<false>,
    ends: Ends,
    /// First all for leaving, then all for entering. They can be 0.
    prices: Vec<f64>,
    largest: f64,
}

impl<'a, const PATH: bool> AveragedArcs<'a, PATH> {
    pub(crate) fn new(original: &'a Matrix<false>, ends: Ends, prices: Vec<f64>) -> Self {
        let largest = ends.largest + 2.0 * largest_of(&prices);
        Self {
            original,
            ends,
            prices,
            largest,
        }
    }

    #[inline]
    fn arc(&self, from: usize, to: usize) -> f64 {
        let cost = if PATH {
            self.ends.cost_of(self.original, from, to)
        } else {
            self.original.cost(from, to)
        };
        cost + (self.prices[from] + self.prices[self.ends.cities + to])
    }

    /// What both directions cost. An arc that no path can use costs as much as the way back. Then the mean of
    /// both is what the path pays, however dear the unused one was.
    #[inline]
    fn there_and_back(&self, from: usize, to: usize) -> [f64; 2] {
        if PATH {
            if let Some([last, start]) = self.ends.locked {
                if [from, to] == [last, start] || [from, to] == [start, last] {
                    return [0.0; 2];
                }
                if from == last || to == start {
                    return [self.arc(to, from); 2];
                }
                if from == start || to == last {
                    return [self.arc(from, to); 2];
                }
            }
        }
        [self.arc(from, to), self.arc(to, from)]
    }
}

impl<const PATH: bool> Costs for AveragedArcs<'_, PATH> {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = true;
    const SKEWED: bool = true;

    fn cities(&self) -> usize {
        self.ends.cities
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        // Always in the same order, so that rounding is the same in both directions. Halving first, because
        // the sum of the largest costs there may be would overflow.
        let [there, back] = self.there_and_back(from.min(to), from.max(to));
        there / 2.0 + back / 2.0
    }

    #[inline]
    fn skew(&self, from: usize, to: usize) -> f64 {
        let [there, back] = self.there_and_back(from, to);
        there / 2.0 - back / 2.0
    }

    fn largest(&self) -> f64 {
        self.largest
    }

    #[inline]
    fn locked_edge(&self) -> Option<[usize; 2]> {
        if PATH { self.ends.locked } else { None }
    }

    #[inline]
    fn dummy_city(&self) -> Option<usize> {
        let free_end = PATH && self.ends.cities > self.ends.real_cities;
        free_end.then(|| self.ends.cities - 1)
    }
}

/// Other asymmetric costs plus the prices for leaving and entering. They may be negative. Every tour costs more
/// by the same amount.
pub(crate) struct PricedArcs<'a, C> {
    costs: &'a C,
    prices: Vec<f64>,
    unit: f64,
    largest: f64,
}

impl<'a, C: Costs> PricedArcs<'a, C> {
    pub(crate) fn new(costs: &'a C, prices: Vec<f64>, unit: f64) -> Self {
        let largest = costs.largest() + 2.0 * largest_of(&prices);
        Self {
            costs,
            prices,
            unit,
            largest,
        }
    }
}

impl<C: Costs> Costs for PricedArcs<'_, C> {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = false;

    fn cities(&self) -> usize {
        self.costs.cities()
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        let prices = self.prices[from] + self.prices[self.costs.cities() + to];
        self.costs.cost(from, to) + prices
    }

    fn cost_without_prices(&self, from: usize, to: usize) -> f64 {
        self.costs.cost(from, to)
    }

    fn largest(&self) -> f64 {
        self.largest
    }

    #[inline]
    fn temperature_unit(&self) -> Option<f64> {
        Some(self.unit)
    }
}

/// The size of the largest price.
fn largest_of(prices: &[f64]) -> f64 {
    prices.iter().fold(0.0, |a, b| a.max(b.abs()))
}
