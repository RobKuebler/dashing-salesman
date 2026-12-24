use std::sync::atomic::AtomicBool;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use crate::costs::{AnyCosts, Coordinates, Rounding, with_costs};
use crate::dynamic_programming::{MAX_CITIES, best_order};
use crate::error::{Error, check_stop};
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::search::find_order;
use crate::trip::Trip;
use crate::watch::{Limit, Watch};

/// With fewer cities, one core is used.
const CITIES_FOR_SEVERAL_THREADS: usize = 10_000;
/// There is at most one thread for this many cities.
const CITIES_PER_THREAD: usize = 1_000;

impl Instance {
    /// Finds a very good tour or path within `time_budget`. With up to 14 cities it returns at
    /// once, otherwise it uses all the time. If that is too short to build any tour, it takes
    /// longer.
    ///
    /// `threads` is the number of threads to use, by default one per physical core. Only round trips
    /// given as coordinates with at least 10,000 cities use more than one, and at most one per 1,000
    /// cities. Everything else runs on one, whatever `threads` says.
    ///
    /// The same `seed` need not give the same result twice, because the search depends on the clock.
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
        let ends = self.endpoints;
        let watch = &mut Watch::new(limit, stop);
        let threads = self.threads(threads);
        let order = match &self.costs {
            AnyCosts::Euclidean(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::Rounded(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::RoundedUp(costs) => find_order_along_curve(costs, ends, threads, watch, seed),
            AnyCosts::Symmetric(costs) => find_order(costs, ends, threads, watch, seed),
            AnyCosts::Asymmetric(_) => {
                return Err(Error::Invalid(format!(
                    "solve cannot handle asymmetric instances with more than {MAX_CITIES} cities \
                     yet, and there are {}",
                    self.cities()
                )));
            }
        }?;
        Ok(self.trip(order))
    }

    /// How many threads the search uses if the user wants `threads`.
    pub(crate) fn threads(&self, threads: Option<usize>) -> usize {
        let cities = self.cities();
        let matrix = matches!(self.costs, AnyCosts::Symmetric(_) | AnyCosts::Asymmetric(_));
        let path = self.endpoints != EndpointMode::RoundTrip;
        if matrix || path || cities < CITIES_FOR_SEVERAL_THREADS {
            return 1;
        }
        let threads = threads.unwrap_or_else(physical_cores);
        threads.min(cities / CITIES_PER_THREAD)
    }
}

/// The number of physical cores this program may use.
fn physical_cores() -> usize {
    // Only this one respects the limits of containers, but it counts logical cores.
    let logical = available_parallelism().map_or(1, |count| count.get());
    logical.min(num_cpus::get_physical())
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
    let new = |city| {
        let place = cities.iter().position(|&other| other == city);
        place.expect("the curve visits every city")
    };
    let endpoints = match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => endpoints,
        EndpointMode::FixedStart { start } => EndpointMode::FixedStart { start: new(start) },
        EndpointMode::FixedStartAndEnd { start, end } => EndpointMode::FixedStartAndEnd {
            start: new(start),
            end: new(end),
        },
    };
    let order = find_order(&costs.renumbered(&cities), endpoints, threads, watch, seed)?;
    Ok(order.into_iter().map(|city| cities[city]).collect())
}
