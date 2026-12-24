use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::branch_and_bound::{Ends, Outcome, Until, branch_and_bound};
use crate::costs::{AnyCosts, Coordinates, Costs, Matrix, Rounding};
use crate::error::{Error, check_stop};
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::kd_tree::KdTree;
use crate::lower_bound::{Check, NearCheck};
use crate::matrix_lower_bound::{RowCheck, has_whole_costs};
use crate::path::with_round_trip;
use crate::trip::Trip;

/// How long the search for the first tour takes per city, from this many cities on.
const START_PER_CITY: Duration = Duration::from_millis(2);
const CITIES_FOR_LONG_START: usize = 100;
/// How long it takes for fewer cities.
const SHORT_START: Duration = Duration::from_millis(25);

/// The result of an exact solve: the best tour or path it found, and what it could prove about it.
#[derive(Clone, Debug, PartialEq)]
pub struct ExactTrip {
    /// The cities as they are visited, in the same form as in [`Trip::order`].
    pub order: Vec<usize>,
    /// The sum of the costs along `order`, including the way back in a round trip.
    pub cost: f64,
    /// A cost that no tour or path of the instance can beat. Equals `cost` if that is proven optimal and all
    /// costs are whole numbers.
    pub lower_bound: f64,
    /// How far `cost` is above `lower_bound`, as a percentage of `lower_bound`. Infinite if only
    /// `lower_bound` is 0.
    pub gap_percent: f64,
    /// Whether it is proven that no cheaper one exists. With fractional costs, or if a tour costs
    /// 2^53 or more, it means that none is cheaper by more than one billionth of `cost`.
    pub proven_optimal: bool,
}

impl ExactTrip {
    pub(crate) fn new(trip: Trip, lower_bound: f64, proven_optimal: bool) -> Self {
        let Trip { order, cost } = trip;
        let gap_percent = if cost > lower_bound {
            (cost - lower_bound) / lower_bound * 100.0
        } else {
            0.0
        };
        Self {
            order,
            cost,
            lower_bound,
            gap_percent,
            proven_optimal,
        }
    }
}

impl Instance {
    /// Looks for an optimal tour or path and a proof that no cheaper one exists. If `time_budget` runs out
    /// before that, it returns the best one so far, a lower bound and the gap between them. If the
    /// time is too short to build any tour and to compare all pairs of cities once, it takes longer.
    ///
    /// Without a time budget, it runs until there is a proof. Only if so many edges could be part of a
    /// better tour that a proof is out of reach, it stops early. That is typical for instances with
    /// more than about 1,000 cities.
    ///
    /// Setting `stop` from another thread ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] if `stop` was set.
    pub fn solve_exact(
        &self,
        time_budget: Option<Duration>,
        stop: &AtomicBool,
    ) -> Result<ExactTrip, Error> {
        let began = Instant::now();
        check_stop(stop)?;
        let budget = time_budget.unwrap_or(Duration::MAX);
        let for_start = if self.cities() < CITIES_FOR_LONG_START {
            SHORT_START
        } else {
            START_PER_CITY.saturating_mul(self.cities() as u32)
        };
        // The proof needs some of the time in any case.
        let start = self.solve(for_start.min(budget / 2), 0, Some(1), stop)?;
        let until = Until {
            began,
            budget,
            parts: usize::MAX,
        };
        self.prove_optimal(start, until, stop)
    }

    /// The part of [`solve_exact`](Self::solve_exact) that comes after the first tour. `start` can be
    /// any tour, or any path with the right ends.
    pub(crate) fn prove_optimal(
        &self,
        start: Trip,
        until: Until,
        stop: &AtomicBool,
    ) -> Result<ExactTrip, Error> {
        // With so few cities in the round trip, counting the dummy city, there is only one.
        let (locked, dummy) = match self.endpoints {
            EndpointMode::RoundTrip => (false, 0),
            EndpointMode::FixedStartAndEnd { .. } => (true, 0),
            EndpointMode::FixedStart { .. } => (true, 1),
            EndpointMode::FreeEnds => (false, 1),
        };
        let cities = self.cities() + dummy;
        if cities <= 2 || cities == 3 && (locked || self.symmetric()) {
            let cost = start.cost;
            return Ok(ExactTrip::new(start, cost, true));
        }
        let Outcome {
            best,
            lower_bound,
            proven,
        } = match &self.costs {
            AnyCosts::Euclidean(costs) => self.with_coordinates(costs, start, until, stop),
            AnyCosts::Rounded(costs) => self.with_coordinates(costs, start, until, stop),
            AnyCosts::RoundedUp(costs) => self.with_coordinates(costs, start, until, stop),
            AnyCosts::Symmetric(costs) => self.with_matrix(costs, start, until, stop),
            AnyCosts::Asymmetric(costs) => self.with_matrix(costs, start, until, stop),
        }?;
        Ok(ExactTrip::new(best, lower_bound, proven))
    }

    fn with_matrix<const SYMMETRIC: bool>(
        &self,
        costs: &Matrix<SYMMETRIC>,
        start: Trip,
        until: Until,
        stop: &AtomicBool,
    ) -> Result<Outcome, Error> {
        let whole = has_whole_costs(costs, self.endpoints);
        let check = RowCheck { costs, whole, stop };
        self.search_exactly::<_, SYMMETRIC>(&check, self.endpoints, &|city| city, start, until)
    }

    fn with_coordinates<R: Rounding>(
        &self,
        costs: &Coordinates<R>,
        start: Trip,
        until: Until,
        stop: &AtomicBool,
    ) -> Result<Outcome, Error> {
        // Cities with close places then have close numbers, which is faster.
        let cities = along_hilbert_curve(&costs.xy);
        let costs = &costs.renumbered(&cities);
        let near = &KdTree::new(&costs.xy);
        let check = NearCheck { costs, near, stop };
        let endpoints = self.endpoints.renumbered(&cities);
        self.search_exactly::<_, true>(&check, endpoints, &|city| cities[city], start, until)
    }

    /// `original` says which city of this instance one of `check` and `endpoints` is.
    fn search_exactly<K: Check, const SYMMETRIC: bool>(
        &self,
        check: &K,
        endpoints: EndpointMode,
        original: &dyn Fn(usize) -> usize,
        start: Trip,
        until: Until,
    ) -> Result<Outcome, Error> {
        with_round_trip!(check.costs(), endpoints, tour_costs, open => {
            let ends = Ends {
                mode: endpoints,
                locked: tour_costs.locked_edge(),
                dummy: tour_costs.dummy_city(),
            };
            let trip = |order| self.trip(open(order).into_iter().map(original).collect());
            branch_and_bound::<_, SYMMETRIC>(check, ends, &trip, start, until)
        })
    }
}
