use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, assert_close, for_each_case};
use crate::watch::Limit;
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
fn finds_valid_round_trips_from_15_cities_on() {
    let test = |case: &Case| {
        if !case.symmetric() || case.endpoints != EndpointMode::RoundTrip {
            return;
        }
        let stop = &AtomicBool::new(false);
        let trip = case.instance.solve(Duration::from_millis(5), 0, None, stop);
        let trip = trip.unwrap();
        case.check(&trip);
    };
    for_each_case(15..=16, test);
    for_each_case(100..=100, test);
}

/// 30 cities on a circle, in random order. The way around it is the only optimum.
#[test]
fn finds_the_way_around_a_circle() {
    let angle = |city: usize| (city * 7 % 30) as f64 / 30.0 * std::f64::consts::TAU;
    let xy: Vec<_> = (0..30)
        .map(|city| [100.0 * angle(city).cos(), 100.0 * angle(city).sin()])
        .collect();
    let distance = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let matrix = xy.iter().flat_map(|a| xy.iter().map(|b| distance(a, b)));
    let round_trip = EndpointMode::RoundTrip;
    for instance in [
        Instance::from_matrix(matrix.collect(), round_trip),
        Instance::from_coordinates(xy.clone(), Metric::Euclidean, round_trip),
    ] {
        let budget = Duration::from_millis(50);
        let trip = instance
            .unwrap()
            .solve(budget, 0, None, &AtomicBool::new(false));
        // Going around by one step of the circle each time: 13 * 7 = 91 = 1 modulo 30.
        assert!(
            trip.unwrap()
                .order
                .into_iter()
                .eq((0..30).map(|i| i * 13 % 30))
        );
    }
}

/// Clusters so small that only the route between them matters. Dynamic programming finds the best
/// one. When this test was written, the search missed it on 1 of the 10 instances, and on 5 without
/// route kicks.
#[test]
fn finds_the_best_route_between_clusters() {
    let euclidean =
        |xy| Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip).unwrap();
    let go = &AtomicBool::new(false);
    let mut random = Random(1);
    let mut missed = Vec::new();
    for number in 0..10 {
        let clusters: Vec<_> = (0..12)
            .map(|_| [random.up_to(1e3), random.up_to(1e3)])
            .collect();
        let cities = (0..600).map(|city| clusters[city % 12].map(|x| x + random.up_to(1e-3)));
        let instance = euclidean(cities.collect());
        let optimum = solve(&euclidean(clusters)).unwrap().cost;
        if instance.search(Limit::Kicks(100), 0, go).unwrap().cost > optimum + 1.0 {
            missed.push(number);
        }
        // Without route kicks, 3 s is not enough here.
        if number == 6 {
            let trip = instance.solve(Duration::from_secs(3), 0, None, go).unwrap();
            assert!(
                trip.cost < optimum + 1.0,
                "{} instead of {optimum}",
                trip.cost
            );
        }
    }
    assert!(missed.len() <= 2, "{missed:?}");
}

fn random_instance(cities: usize) -> Instance {
    let mut random = Random(5);
    let xy = (0..cities).map(|_| [random.up_to(1e3), random.up_to(1e3)]);
    Instance::from_coordinates(xy.collect(), Metric::Euclidean, EndpointMode::RoundTrip).unwrap()
}

#[test]
fn uses_the_time_budget_and_no_more() {
    let instance = random_instance(1_000);
    let budget = Duration::from_millis(500);
    let began = Instant::now();
    instance
        .solve(budget, 0, None, &AtomicBool::new(false))
        .unwrap();
    let time = began.elapsed();
    // Leaves room for slow machines.
    assert!(time >= budget && time < 3 * budget, "took {time:?}");
}

#[test]
fn returns_the_starting_tour_if_there_is_no_time_for_more() {
    let instance = random_instance(1_000);
    let start = instance.greedy_edge_matching(&AtomicBool::new(false));
    assert!(solve(&instance) == start);
}

/// Nothing can be improved here, but the kicks still have to end.
#[test]
fn many_cities_in_one_place_end_in_time() {
    let xy = vec![[1.0, 2.0]; 5_000];
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
    let budget = Duration::from_millis(200);
    let trip = instance
        .unwrap()
        .solve(budget, 0, None, &AtomicBool::new(false));
    assert_eq!(trip.unwrap().cost, 0.0);
}

#[test]
fn paths_and_asymmetric_instances_with_more_than_14_cities_have_to_wait() {
    for endpoints in &ENDPOINT_MODES[1..] {
        let instance = Instance::from_matrix(vec![1.0; 15 * 15], *endpoints).unwrap();
        assert_eq!(
            solve(&instance).unwrap_err().to_string(),
            "solve cannot handle paths with more than 14 cities yet, and there are 15"
        );
    }
    let mut costs = vec![1.0; 15 * 15];
    costs[1] = 2.0;
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    assert_eq!(
        solve(&instance).unwrap_err().to_string(),
        "solve cannot handle asymmetric instances with more than 14 cities yet, and there are 15"
    );
}

#[test]
fn stops_during_the_search() {
    let instance = random_instance(1_000);
    let stop = AtomicBool::new(false);
    let result = thread::scope(|scope| {
        let search = scope.spawn(|| instance.solve(Duration::MAX, 0, None, &stop));
        thread::sleep(Duration::from_millis(500));
        stop.store(true, Ordering::Relaxed);
        search.join().unwrap()
    });
    assert_eq!(result, Err(Error::Stopped));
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
