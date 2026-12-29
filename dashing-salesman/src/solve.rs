use std::sync::atomic::AtomicBool;
use std::thread::available_parallelism;
use std::time::{Duration, Instant};

use crate::asymmetric::find_asymmetric_order;
use crate::costs::{AnyCosts, Coordinates, Matrix, Rounding, with_costs};
use crate::dynamic_programming::{MAX_CITIES, best_order};
use crate::error::{Error, check_stop};
use crate::greedy_edge_matching::greedy_edge_matching;
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::search::find_order;
use crate::trip::Trip;
use crate::watch::{Limit, Tricks, Watch};

/// With fewer cities, one core is used.
const CITIES_FOR_SEVERAL_THREADS: usize = 10_000;
/// There is at most one thread for this many cities.
const CITIES_PER_THREAD: usize = 1_000;

impl Instance {
    /// Finds a very good tour or path within `time_budget`. With up to 14 cities it returns at
    /// once, otherwise it uses all the time. If that is too short to build any tour, it takes
    /// longer.
    ///
    /// `threads` is the number of threads to use, by default one per physical core. Only instances
    /// given as coordinates with at least 10,000 cities use more than one, and at most one per 1,000
    /// cities. Everything else runs on one, whatever `threads` says. Round trips given as
    /// coordinates, with up to 10,000 cities and at least 3 ms of time per city, also run on one,
    /// because there `solve` combines many tours instead of improving a single one.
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
        watch.tricks = Tricks::from_env();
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
            AnyCosts::Symmetric(costs) if watch.tricks.renumber => {
                along_first_tour(costs, ends, watch.stop, |costs, ends| {
                    find_order(costs, ends, threads, watch, seed)
                })
            }
            AnyCosts::Symmetric(costs) => find_order(costs, ends, threads, watch, seed),
            AnyCosts::Asymmetric(costs) if watch.tricks.renumber => {
                along_first_tour(costs, ends, watch.stop, |costs, ends| {
                    find_asymmetric_order(costs, ends, watch, seed)
                })
            }
            AnyCosts::Asymmetric(costs) => find_asymmetric_order(costs, ends, watch, seed),
        }?;
        Ok(self.trip(order))
    }

    /// How many threads the search uses if the user wants `threads`.
    pub(crate) fn threads(&self, threads: Option<usize>) -> usize {
        let cities = self.cities();
        let matrix = matches!(self.costs, AnyCosts::Symmetric(_) | AnyCosts::Asymmetric(_));
        if matrix || cities < CITIES_FOR_SEVERAL_THREADS {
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
    let endpoints = endpoints.renumbered(&cities);
    let order = find_order(&costs.renumbered(&cities), endpoints, threads, watch, seed)?;
    Ok(order.into_iter().map(|city| cities[city]).collect())
}

/// Lets `find` see the cities in the order of a greedy tour, for matrices, which have no curve to go along. So
/// cities that are close to each other are close in memory. Holds a second copy of the matrix.
pub(crate) fn along_first_tour<const SYMMETRIC: bool>(
    costs: &Matrix<SYMMETRIC>,
    endpoints: EndpointMode,
    stop: &AtomicBool,
    find: impl FnOnce(&Matrix<SYMMETRIC>, EndpointMode) -> Result<Vec<usize>, Error>,
) -> Result<Vec<usize>, Error> {
    let cities = greedy_edge_matching(costs, EndpointMode::RoundTrip, stop)?;
    let order = find(&costs.renumbered(&cities), endpoints.renumbered(&cities))?;
    Ok(order.into_iter().map(|city| cities[city]).collect())
}
