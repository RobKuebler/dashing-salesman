//! The heuristic solve of asymmetric round trips. It works on the matrix itself, and its search never
//! reverses a stretch of the tour, because that would change what every arc in it costs.

use std::sync::atomic::AtomicBool;

use crate::assignment::assignment;
use crate::candidates::Candidates;
use crate::cheapest_arcs::CheapestArcs;
use crate::city_prices::{PriceRounds, SparseGraph, best_prices_from, center};
use crate::costs::{Costs, Matrix, Unrounded};
use crate::error::{Error, check_stop};
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::instance::EndpointMode;
use crate::lower_bound::add_all;
use crate::random::Random;
use crate::search::Search;
use crate::watch::Watch;

/// How many arcs out of and into each city are candidates.
const PER_CITY: usize = 8;
/// How many price rounds there are, unless the time runs out.
const ROUNDS: usize = 300;
/// A detour of more mean edges than this must come from missing connections. Without any, the most
/// seen were about 20, with whole-number costs that are often 0.
const ABSURD_DETOUR: f64 = 30.0;

/// Finds a very good round trip. `matrix` is a copy because the prices are added to it in place: two
/// more numbers per arc would slow the search down.
pub(crate) fn find_round_trip(
    matrix: Matrix<false>,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    if matrix.cities <= 2 {
        return Ok((0..matrix.cities).collect());
    }
    let prices = GuidingPrices::of_assignment(&matrix, watch.stop)?;
    let (prices, unit) = prices.improved(&matrix, watch)?;
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let costs = PricedArcs::new(matrix, prices.prices, unit, watch.stop)?;
    let mut arcs: Vec<_> = prices.cheapest.arcs().collect();
    arcs.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let arcs: Vec<_> = arcs.into_iter().map(|(_, arc)| arc).collect();
    let round_trip = EndpointMode::RoundTrip;
    let start = greedy_edge_matching_after(&costs, round_trip, &arcs, watch.stop)?;
    let (search, cooling) = Search::improved(&costs, &candidates, start, watch)?;
    search.finish(cooling, watch, &mut Random(seed))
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

    pub(crate) fn of_assignment(costs: &Matrix<false>, stop: &AtomicBool) -> Result<Self, Error> {
        let mut prices = assignment(costs, stop)?.prices;
        center(&mut prices);
        Self::new(costs, prices, stop)
    }

    /// Improves the prices with 1-trees. Also returns the unit for the temperature: how much dearer the
    /// fifth candidate of a city typically is than the first. If most cities have few connections, that
    /// is about 1e9, and the search would accept everything. The mean edge of the tree replaces it then.
    ///
    /// The rounds only know few arcs per city, and the prices can make others cheap. So the new prices
    /// only count if their tree is still better than the first one after adding the arcs that are
    /// cheapest now.
    pub(crate) fn improved(
        self,
        costs: &Matrix<false>,
        watch: &mut Watch,
    ) -> Result<(Self, f64), Error> {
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
        Ok((prices, if absurd { smaller } else { detour }))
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
        Ok(Self {
            matrix,
            prices,
            unit,
        })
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
