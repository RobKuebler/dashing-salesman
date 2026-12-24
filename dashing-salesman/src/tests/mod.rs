//! Tests go through the public [`Instance`](crate::Instance) wherever they can. They live inside
//! the crate so that tests of the search itself can share [`cases`].

mod cases;
mod improvement;
mod instance;
mod solve;
