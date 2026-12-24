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

mod costs;
mod dynamic_programming;
mod error;
mod greedy_edge_matching;
mod improvement;
mod initial_city;
mod insertion;
mod instance;
mod kd_tree;
mod nearest_city;
mod solve;
mod trip;

pub use error::Error;
pub use improvement::Move;
pub use initial_city::InitialCity;
pub use instance::{EndpointMode, Instance, Metric};
pub use trip::Trip;

#[cfg(test)]
mod tests;
