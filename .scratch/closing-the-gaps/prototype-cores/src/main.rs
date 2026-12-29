//! Tickets 10 and 11: ways to use several cores, for round trips given as coordinates.
//!
//!     cores FILE.tsp BUDGET SEED OUT SEARCHES THREADS ROUNDS none|best|current
//!     cores FILE.tsp BUDGET SEED OUT solve [THREADS]
//!     cores FILE.tsp BUDGET SEED OUT eax library
//!     cores FILE.tsp BUDGET SEED OUT eax THREADS MICROSECONDS
//!     cores FILE.tsp BUDGET SEED OUT compare TOURS GENERATIONS THREADS
//!
//! The library's own files are compiled in, so this measures its real search without changing it.
//! `solve` is the library's solve, on one thread by default. It combines tours (EAX) where that pays off.
//! `eax` does so at any size and budget: the library's on one thread, or spread over several, with the time on the
//! clock to plan per tour and city. `compare` runs both EAX for a fixed number of generations per stage, however long
//! that takes up to BUDGET, and writes no tour.
#![allow(dead_code, unused_imports)]

#[path = "../../../../dashing-salesman/src/assignment.rs"]
mod assignment;
#[path = "../../../../dashing-salesman/src/asymmetric.rs"]
mod asymmetric;
#[path = "../../../../dashing-salesman/src/branch_and_bound.rs"]
mod branch_and_bound;
#[path = "../../../../dashing-salesman/src/candidates.rs"]
mod candidates;
#[path = "../../../../dashing-salesman/src/cheapest_arcs.rs"]
mod cheapest_arcs;
#[path = "../../../../dashing-salesman/src/city_prices.rs"]
mod city_prices;
#[path = "../../../../dashing-salesman/src/costs.rs"]
mod costs;
mod crossover {
    // The library's file, see build.rs.
    include!(concat!(env!("OUT_DIR"), "/crossover.rs"));
    pub(crate) mod spread;
}
#[path = "../../../../dashing-salesman/src/dynamic_programming.rs"]
mod dynamic_programming;
#[path = "../../../../dashing-salesman/src/error.rs"]
mod error;
#[path = "../../../../dashing-salesman/src/exact_solve.rs"]
mod exact_solve;
#[path = "../../../../dashing-salesman/src/greedy_edge_matching.rs"]
mod greedy_edge_matching;
#[path = "../../../../dashing-salesman/src/hilbert_curve.rs"]
mod hilbert_curve;
#[path = "../../../../dashing-salesman/src/improvement.rs"]
mod improvement;
#[path = "../../../../dashing-salesman/src/initial_city.rs"]
mod initial_city;
#[path = "../../../../dashing-salesman/src/insertion.rs"]
mod insertion;
#[path = "../../../../dashing-salesman/src/instance.rs"]
mod instance;
#[path = "../../../../dashing-salesman/src/kd_tree.rs"]
mod kd_tree;
#[path = "../../../../dashing-salesman/src/long_edges.rs"]
mod long_edges;
#[path = "../../../../dashing-salesman/src/lower_bound.rs"]
mod lower_bound;
#[path = "../../../../dashing-salesman/src/matrix_lower_bound.rs"]
mod matrix_lower_bound;
#[path = "../../../../dashing-salesman/src/nearest_city.rs"]
mod nearest_city;
#[path = "../../../../dashing-salesman/src/one_tree.rs"]
mod one_tree;
#[path = "../../../../dashing-salesman/src/path.rs"]
mod path;
#[path = "../../../../dashing-salesman/src/pieces.rs"]
mod pieces;
#[path = "../../../../dashing-salesman/src/random.rs"]
mod random;
#[path = "../../../../dashing-salesman/src/running_sums.rs"]
mod running_sums;
#[path = "../../../../dashing-salesman/src/search.rs"]
mod search;
#[path = "../../../../dashing-salesman/src/solve.rs"]
mod solve;
#[path = "../../../../dashing-salesman/src/tour.rs"]
mod tour;
#[path = "../../../../dashing-salesman/src/trip.rs"]
mod trip;
#[path = "../../../../dashing-salesman/src/watch.rs"]
mod watch;
mod ways;

pub use error::Error;
pub use exact_solve::ExactTrip;
pub use improvement::Move;
pub use initial_city::InitialCity;
pub use instance::{EndpointMode, Instance, Metric};
pub use trip::Trip;

#[cfg(test)]
mod tests;

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crossover::spread::Plan;
use watch::{Limit, Watch};
use ways::{Eax, How, Take, Way};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [file, budget, seed, out, way @ ..] = &args[..] else {
        panic!("too few arguments, see the top of main.rs");
    };
    let text = std::fs::read_to_string(file).unwrap();
    let metric = if text.contains("CEIL_2D") {
        Metric::RoundedUp
    } else {
        Metric::Rounded
    };
    let xy: Vec<[f64; 2]> = (text.lines())
        .skip_while(|line| !line.starts_with("NODE_COORD"))
        .skip(1)
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .take_while(|parts| parts.len() == 3)
        .map(|parts| [parts[1].parse().unwrap(), parts[2].parse().unwrap()])
        .collect();
    let cities = xy.len();
    let instance = Instance::from_coordinates(xy, metric, EndpointMode::RoundTrip).unwrap();
    let (budget, seed) = (
        Duration::from_secs_f64(budget.parse().unwrap()),
        seed.parse().unwrap(),
    );
    let stop = &AtomicBool::new(false);
    let began = Instant::now();
    let (order, kicks) = match way {
        [solve, threads @ ..] if solve == "solve" => {
            let threads = threads
                .first()
                .map_or(1, |threads| threads.parse().unwrap());
            let trip = instance.solve(budget, seed, Some(threads), stop).unwrap();
            (trip.order, 0)
        }
        [eax, how @ ..] if eax == "eax" => {
            let eax = match how {
                [library] if library == "library" => Eax::Library,
                [threads, microseconds] => Eax::Spread(Plan {
                    threads: threads.parse().unwrap(),
                    time_per_tour: Duration::from_secs_f64(
                        microseconds.parse::<f64>().unwrap() / 1e6,
                    ),
                }),
                _ => panic!("wrong arguments, see the top of main.rs"),
            };
            let watch = &mut Watch::new(Limit::Time { began, budget }, stop);
            ways::solve(&instance, How::Eax(eax), watch, seed).unwrap()
        }
        [compare, tours, generations, threads] if compare == "compare" => {
            let watch = &mut Watch::new(Limit::Time { began, budget }, stop);
            let [tours, generations, threads] =
                [tours, generations, threads].map(|number| number.parse().unwrap());
            let eax = Eax::Compare {
                tours,
                generations,
                threads,
            };
            ways::solve(&instance, How::Eax(eax), watch, seed).unwrap();
            return;
        }
        [searches, threads, rounds, take] => {
            let way = Way {
                searches: searches.parse().unwrap(),
                threads: threads.parse().unwrap(),
                rounds: rounds.parse().unwrap(),
                take: match take.as_str() {
                    "none" => Take::Nothing,
                    "best" => Take::BestSoFar,
                    "current" => Take::BestNow,
                    other => panic!("{other} is not none, best or current"),
                },
            };
            let watch = &mut Watch::new(Limit::Time { began, budget }, stop);
            ways::solve(&instance, How::Search(way), watch, seed).unwrap()
        }
        _ => panic!("wrong arguments, see the top of main.rs"),
    };
    let wall = began.elapsed().as_secs_f64();
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let peak = status
        .lines()
        .find(|line| line.starts_with("VmHWM"))
        .unwrap();
    // measure.py keeps lines that begin with "n=".
    eprintln!(
        "n={cities} wall={wall:.3} kicks={kicks} {}",
        peak.replace(['\t', ' '], "")
    );
    let order: Vec<_> = order.iter().map(ToString::to_string).collect();
    std::fs::write(out, order.join(" ")).unwrap();
}
