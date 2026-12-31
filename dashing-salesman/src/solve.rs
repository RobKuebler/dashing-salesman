use std::sync::atomic::AtomicBool;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use crate::asymmetric::find_asymmetric_order;
use crate::costs::{AnyCosts, Coordinates, Rounding, with_costs};
use crate::dynamic_programming::{MAX_CITIES, best_order};
use crate::error::{Error, check_stop};
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::search::find_order;
use crate::trip::Trip;
use crate::watch::{Limit, Watch};

impl Instance {
    /// Finds a very good tour or path within `time_budget`. With up to 14 cities it returns at
    /// once, otherwise it uses all the time. If that is too short to build any tour, it takes
    /// longer.
    ///
    /// `threads` is the number of threads to use, by default one per physical core, and never more than
    /// logical cores. Pass 1 if you run several searches at the same time.
    ///
    /// The same `seed` need not give the same result twice, because the search depends on the clock.
    /// Setting `stop` from another thread ends the call. Returns the trip.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if `threads` is 0, and [`Error::Stopped`] if `stop` was set.
    pub fn solve(
        &self,
        time_budget: Duration,
        seed: u64,
        threads: Option<usize>,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        let began = Instant::now();
        if threads == Some(0) {
            return Err(Error::Invalid(
                "threads is 0, but must be at least 1".into(),
            ));
        }
        check_stop(stop)?;
        if self.cities() <= MAX_CITIES {
            let order = with_costs!(&self.costs, costs => best_order(costs, self.endpoints));
            return Ok(self.trip(order));
        }
        let budget = time_budget;
        self.search(Limit::Time { began, budget }, seed, threads, stop)
    }

    /// The heuristic part of [`solve`](Self::solve), for any number of cities.
    pub(crate) fn search(
        &self,
        limit: Limit,
        seed: u64,
        threads: Option<usize>,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        let watch = &mut Watch::new(limit, stop);
        self.search_with(watch, seed, threads)
    }

    pub(crate) fn search_with(
        &self,
        watch: &mut Watch,
        seed: u64,
        threads: Option<usize>,
    ) -> Result<Trip, Error> {
        let ends = self.endpoints;
        let threads = self.threads(threads);
        let order = match &self.costs {
            AnyCosts::Euclidean(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::Rounded(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::RoundedUp(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::Symmetric(costs) => find_order(costs, ends, threads, watch, seed),
            AnyCosts::Asymmetric(costs) => find_asymmetric_order(costs, ends, threads, watch, seed),
        }?;
        Ok(self.trip(order))
    }

    /// How many threads the search uses if the user wants `threads`.
    pub(crate) fn threads(&self, threads: Option<usize>) -> usize {
        // Each thread has a whole tour, so more than there are cores would only slow the others down.
        threads.unwrap_or_else(physical_cores).min(logical_cores())
    }
}

/// The number of physical cores this program may use.
fn physical_cores() -> usize {
    // Only the logical ones respect the limits of containers.
    logical_cores().min(num_cpus::get_physical())
}

fn logical_cores() -> usize {
    available_parallelism().map_or(1, |count| count.get())
}

/// Numbers the cities along a Hilbert curve during the search.
fn find_order_along_curve<R: Rounding>(
    costs: &Coordinates<R>,
    endpoints: EndpointMode,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let cities = along_hilbert_curve(&costs.xy);
    let endpoints = endpoints.renumbered(&cities);
    let order = find_order(&costs.renumbered(&cities), endpoints, threads, watch, seed)?;
    Ok(order.into_iter().map(|city| cities[city]).collect())
}
