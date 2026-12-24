//! Tests go through the public [`Instance`](crate::Instance) wherever they can. They live inside
//! the crate so that tests of the search itself can share [`cases`].

mod cases;
mod insertion;
mod instance;
mod nearest_city;
mod solve;
