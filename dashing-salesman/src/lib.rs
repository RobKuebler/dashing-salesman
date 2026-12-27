//! A fast traveling salesman solver.
//!
//! ```
//! use std::sync::atomic::AtomicBool;
//! use std::time::Duration;
//!
//! use dashing_salesman::{EndpointMode, Instance, Metric};
//!
//! let cities = vec![[0.0, 0.0], [3.0, 4.0], [0.0, 4.0], [3.0, 0.0]];
//! let instance = Instance::from_coordinates(cities, Metric::Euclidean, EndpointMode::RoundTrip)?;
//! let trip = instance.solve(Duration::from_secs(1), 0, None, &AtomicBool::new(false))?;
//! assert_eq!(trip.order, [0, 2, 1, 3]);
//! assert_eq!(trip.cost, 14.0);
//! # Ok::<(), dashing_salesman::Error>(())
//! ```

// Runs the examples of the crate's README with `cargo test --doc`.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;

mod assignment;
mod asymmetric;
mod branch_and_bound;
mod candidates;
mod cheapest_arcs;
mod city_prices;
mod costs;
mod crossover;
mod dynamic_programming;
mod error;
mod exact_solve;
mod greedy_edge_matching;
mod hilbert_curve;
mod improvement;
mod initial_city;
mod insertion;
mod instance;
mod kd_tree;
mod long_edges;
mod lower_bound;
mod matrix_lower_bound;
mod nearest_city;
mod one_tree;
mod path;
mod pieces;
mod random;
mod running_sums;
mod search;
mod solve;
mod tour;
mod trip;
mod watch;

pub use error::Error;
pub use exact_solve::ExactTrip;
pub use improvement::Move;
pub use initial_city::InitialCity;
pub use instance::{EndpointMode, Instance, Metric};
pub use trip::Trip;

#[cfg(test)]
mod tests;
