use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::cases::{assert_close, for_each_case};
use crate::{EndpointMode, Error, Instance, Metric, Trip};

const ENDPOINT_MODES: [EndpointMode; 4] = [
    EndpointMode::RoundTrip,
    EndpointMode::FixedStartAndEnd { start: 3, end: 2 },
    EndpointMode::FixedStart { start: 3 },
    EndpointMode::FreeEnds,
];

fn solve(instance: &Instance) -> Result<Trip, Error> {
    instance.solve(Duration::ZERO, 0, None, &AtomicBool::new(false))
}

#[test]
fn finds_the_optimum_of_tiny_instances() {
    for_each_case(1..=7, |case| {
        let trip = solve(&case.instance).unwrap();
        case.check(&trip);
        assert_close(trip.cost, case.brute_force(), &case.name);
    });
}

/// Every step from a city to the next one costs 1, from the last one to city 0 too, and
/// everything else costs 10.
#[test]
fn finds_the_only_optimum_of_14_cities_in_a_one_way_circle() {
    let mut costs = vec![10.0; 14 * 14];
    for city in 0..14 {
        costs[city * 14 + (city + 1) % 14] = 1.0;
    }
    for endpoints in ENDPOINT_MODES {
        let trip = solve(&Instance::from_matrix(costs.clone(), endpoints).unwrap()).unwrap();
        let first = trip.order[0];
        assert!(
            (0..14).all(|i| trip.order[i] == (first + i) % 14),
            "{endpoints:?}: {:?}",
            trip.order
        );
        let steps = if endpoints == EndpointMode::RoundTrip {
            14.0
        } else {
            13.0
        };
        assert_eq!(trip.cost, steps, "{endpoints:?}");
    }
}

#[test]
fn calculates_each_metric() {
    // The distances are 2.5, 3.2015... and 2.
    let xy = vec![[0.0, 0.0], [2.5, 0.0], [2.5, 2.0]];
    for (metric, cost) in [
        (Metric::Euclidean, 2.5 + 2.0 + 10.25f64.sqrt()),
        (Metric::Rounded, 3.0 + 2.0 + 3.0),
        (Metric::RoundedUp, 3.0 + 2.0 + 4.0),
    ] {
        let instance = Instance::from_coordinates(xy.clone(), metric, EndpointMode::RoundTrip);
        assert_close(
            solve(&instance.unwrap()).unwrap().cost,
            cost,
            &format!("{metric:?}"),
        );
    }
}

#[test]
fn rounding_keeps_distances_too_large_for_an_integer() {
    for metric in [Metric::Rounded, Metric::RoundedUp] {
        let xy = vec![[0.0, 0.0], [1e30, 0.0]];
        let instance = Instance::from_coordinates(xy, metric, EndpointMode::FreeEnds).unwrap();
        assert_eq!(solve(&instance).unwrap().cost, 1e30);
    }
}

#[test]
fn one_city_costs_nothing() {
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start: 0, end: 0 },
        EndpointMode::FixedStart { start: 0 },
        EndpointMode::FreeEnds,
    ] {
        let trip = solve(&Instance::from_matrix(vec![f64::NAN], endpoints).unwrap()).unwrap();
        assert_eq!(trip.order, [0]);
        assert_eq!(trip.cost.to_bits(), 0f64.to_bits(), "not even -0.0");
    }
}

#[test]
fn a_round_trip_of_two_cities_counts_both_costs() {
    let costs = vec![0.0, 3.0, 5.0, 0.0];
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    assert_eq!(solve(&instance).unwrap().cost, 8.0);
}

#[test]
fn nearly_equal_costs_become_the_same_in_both_directions() {
    let costs = vec![0.0, 1e6, 1e6 + 0.5e-6, 0.0];
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    assert_eq!(solve(&instance).unwrap().cost, 2e6);
}

#[test]
fn more_than_14_cities_have_to_wait() {
    for endpoints in ENDPOINT_MODES {
        let instance = Instance::from_matrix(vec![1.0; 15 * 15], endpoints).unwrap();
        assert_eq!(
            solve(&instance).unwrap_err().to_string(),
            "solve cannot handle more than 14 cities yet, and there are 15"
        );
    }
}

#[test]
fn stops_when_told_to() {
    let instance = Instance::from_matrix(vec![1.0], EndpointMode::RoundTrip).unwrap();
    let stopped = instance.solve(Duration::MAX, 0, Some(1), &AtomicBool::new(true));
    assert_eq!(stopped, Err(Error::Stopped));
}

#[test]
fn needs_a_thread() {
    let instance = Instance::from_matrix(vec![1.0], EndpointMode::RoundTrip).unwrap();
    let result = instance.solve(Duration::MAX, 0, Some(0), &AtomicBool::new(false));
    assert_eq!(
        result.unwrap_err().to_string(),
        "threads is 0, but must be at least 1"
    );
}
