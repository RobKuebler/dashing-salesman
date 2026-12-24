//! The heuristic solve of asymmetric round trips, on the matrix itself. There are two searches:
//!
//! - One never reverses a stretch of the tour, because that would change what every arc in it costs.
//! - The other is the one for symmetric instances, on the mean of both directions. It reverses stretches
//!   and pays for what that changes. It is better where the costs are nearly symmetric.
//!
//! [`Choice`] says which of them a matrix gets.

use std::sync::atomic::AtomicBool;

use crate::assignment::assignment;
use crate::candidates::Candidates;
use crate::cheapest_arcs::CheapestArcs;
use crate::city_prices::{PriceRounds, SparseGraph, best_prices_from, center};
use crate::costs::{Costs, Matrix, Unrounded};
use crate::error::{Error, check_stop};
use crate::greedy_edge_matching::{greedy_edge_matching, greedy_edge_matching_after};
use crate::instance::EndpointMode;
use crate::lower_bound::add_all;
use crate::matrix_lower_bound::equalizing_prices;
use crate::random::Random;
use crate::search::{Search, find_order};
use crate::trip::order_cost;
use crate::watch::Watch;

/// How many arcs out of and into each city are candidates.
const PER_CITY: usize = 8;
/// How many price rounds there are, unless the time runs out.
const ROUNDS: usize = 300;
/// A detour of more mean edges than this must come from missing connections. Without any, the most
/// seen were about 20, with whole-number costs that are often 0.
const ABSURD_DETOUR: f64 = 30.0;

/// If the bound from the assignment problem is more than this share below the value of the 1-tree, both
/// searches are tried. Where the costs are nearly symmetric, a cheapest assignment mostly goes back and
/// forth between two cities, so its bound is low.
const FAR_BELOW: f64 = 0.07;

/// Finds a very good round trip. Holds one copy of the matrix, which it rewrites for each search: more
/// numbers per arc would slow the searches down.
pub(crate) fn find_round_trip(
    original: &Matrix<false>,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    if original.cities <= 2 {
        return Ok((0..original.cities).collect());
    }
    let stop = watch.stop;
    let round_trip = EndpointMode::RoundTrip;
    let (guide, both) = match Choice::new(original, watch)? {
        Choice::Symmetric(prices) => {
            let matrix = working_copy(original, Vec::new());
            let costs = symmetric_with(matrix, &prices, stop)?;
            return find_order(&costs, round_trip, 1, watch, seed);
        }
        Choice::WithoutReversals(guide) => (guide, false),
        Choice::Both(guide) => (guide, true),
    };
    let random = &mut Random(seed);
    let Guide { prices, unit } = guide;
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let priced = |memory| {
        let matrix = working_copy(original, memory);
        PricedArcs::new(matrix, prices.prices.clone(), unit, stop)
    };
    let costs = priced(Vec::new())?;
    let mut arcs: Vec<_> = prices.cheapest.arcs().collect();
    arcs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let arcs: Vec<_> = arcs.into_iter().map(|(_, arc)| arc).collect();
    let start = greedy_edge_matching_after(&costs, round_trip, &arcs, stop)?;
    if !both || watch.time_is_up()? {
        return search_from(start, &costs, &candidates, watch, random);
    }

    let tenth = watch.tenth_for_two()?;
    let trial = &mut Watch::new(tenth.starting_now(), stop);
    let never_reversed = search_from(start, &costs, &candidates, trial, random)?;
    let costs = AveragedArcs::new(working_copy(original, costs.into_memory()), stop)?;
    // Without any time left, the first tour has to do.
    let Some(candidates_both_ways) = Candidates::new(&costs, watch)? else {
        return Ok(never_reversed);
    };
    let start = greedy_edge_matching(&costs, round_trip, stop)?;
    let trial = &mut Watch::new(tenth.starting_now(), stop);
    let reversed = search_from(start, &costs, &candidates_both_ways, trial, random)?;

    let cost = |order: &[usize]| order_cost(original, round_trip, order);
    let (from_trial, in_the_end) = if cost(&reversed) < cost(&never_reversed) {
        let start = reversed.clone();
        let order = search_from(start, &costs, &candidates_both_ways, watch, random)?;
        (reversed, order)
    } else {
        let costs = priced(costs.into_memory())?;
        let start = never_reversed.clone();
        let order = search_from(start, &costs, &candidates, watch, random)?;
        (never_reversed, order)
    };
    // The search first accepts worse tours again.
    Ok(if cost(&in_the_end) < cost(&from_trial) {
        in_the_end
    } else {
        from_trial
    })
}

fn search_from<C: Costs>(
    start: Vec<usize>,
    costs: &C,
    candidates: &Candidates,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let (search, cooling) = Search::improved(costs, candidates, start, watch)?;
    search.finish(cooling, watch, random)
}

/// Which searches a matrix gets.
pub(crate) enum Choice {
    /// The one with reversals, because one price per city makes the matrix symmetric. The prices here
    /// are those of the assignment problem.
    Symmetric(Vec<f64>),
    WithoutReversals(Guide),
    /// Both get a try, and the better one goes on.
    Both(Guide),
}

/// What the search without reversals needs to know.
pub(crate) struct Guide {
    pub(crate) prices: GuidingPrices,
    /// The unit for the temperature.
    pub(crate) unit: f64,
}

impl Choice {
    /// Needs 3 cities.
    pub(crate) fn new(costs: &Matrix<false>, watch: &mut Watch) -> Result<Self, Error> {
        if equalizing_prices(costs, watch.stop)?.is_some() {
            return Ok(Self::Symmetric(assignment(costs, watch.stop)?.prices));
        }
        let (prices, bound) = GuidingPrices::of_assignment(costs, watch.stop)?;
        let (guide, value) = prices.improved(costs, watch)?;
        let far_below = value - bound > FAR_BELOW * value;
        // The search with reversals needs 4 cities.
        Ok(if far_below && costs.cities > 3 {
            Self::Both(guide)
        } else {
            Self::WithoutReversals(guide)
        })
    }
}

/// A copy of the matrix to work on, in the memory of an earlier one if there is any. It has room for one
/// more city, because a path can need a dummy city.
pub(crate) fn working_copy(original: &Matrix<false>, mut memory: Vec<f64>) -> Matrix<false> {
    memory.clear();
    memory.reserve_exact((original.cities + 1).pow(2));
    memory.extend_from_slice(&original.costs);
    Matrix {
        costs: memory,
        ..*original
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
        let absurd = detour > ABSURD_DETOUR * smaller;
        let unit = if absurd { smaller } else { detour };
        Ok((Guide { prices, unit }, value))
    }
}

fn add_prices(matrix: &mut Matrix<false>, prices: &[f64], stop: &AtomicBool) -> Result<(), Error> {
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
pub(crate) struct AveragedArcs {
    /// Holds the mean of cities `a` and `b` at row `a` and column `b` if `a` is below `b`, and otherwise
    /// what going from `b` to `a` costs more than that.
    matrix: Matrix<false>,
}

impl AveragedArcs {
    pub(crate) fn new(mut matrix: Matrix<false>, stop: &AtomicBool) -> Result<Self, Error> {
        // Halving first, because the sum of the largest costs there may be would overflow.
        rewrite_pairs(&mut matrix, stop, |there, back| {
            [there / 2.0 + back / 2.0, there / 2.0 - back / 2.0]
        })?;
        Ok(Self { matrix })
    }

    /// The memory of the matrix, for the next [`working_copy`].
    pub(crate) fn into_memory(self) -> Vec<f64> {
        self.matrix.costs
    }
}

impl Costs for AveragedArcs {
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
