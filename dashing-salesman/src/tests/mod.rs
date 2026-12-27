//! Tests go through the public [`Instance`](crate::Instance) wherever they can. They live inside
//! the crate so that tests of the search itself can share [`cases`].

mod assignment;
mod asymmetric;
mod candidates;
mod cases;
mod city_prices;
mod crossover;
mod exact_solve;
mod greedy_edge_matching;
mod hilbert_curve;
mod improvement;
mod insertion;
mod instance;
mod kd_tree;
mod long_edges;
mod lower_bound;
mod measure;
mod memory;
mod nearest_city;
mod one_tree;
mod pieces;
mod running_sums;
mod search;
mod solve;
mod tour;
