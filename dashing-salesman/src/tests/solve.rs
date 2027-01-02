use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, assert_close, for_each_case};
use crate::costs::AnyCosts;
use crate::dynamic_programming::best_order;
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
fn finds_valid_tours_and_paths_from_15_cities_on() {
    let test = |case: &Case| {
        let stop = &AtomicBool::new(false);
        let trip = case.instance.solve(Duration::from_millis(5), 0, None, stop);
        let trip = trip.unwrap();
        case.check(&trip);
    };
    for_each_case(15..=16, test);
    for_each_case(100..=100, test);
}

#[test]
fn many_cities_that_cost_nothing_or_all_the_same() {
    for endpoints in ENDPOINT_MODES {
        for (cost, cities) in [(0.0, 15), (0.0, 300), (7.0, 15), (7.0, 300)] {
            let costs = vec![cost; cities * cities];
            let instance = Instance::from_matrix(costs, endpoints).unwrap();
            let budget = Duration::from_millis(50);
            let trip = instance.solve(budget, 0, None, &AtomicBool::new(false));
            let edges = cities - usize::from(endpoints != EndpointMode::RoundTrip);
            assert_eq!(trip.unwrap().cost, cost * edges as f64);
        }
    }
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
        if instance
            .search(Limit::Kicks(100), 0, Some(1), go)
            .unwrap()
            .cost
            > optimum + 1.0
        {
            missed.push(number);
        }
        // Tests are slow, so for the released library this is about half a millisecond per city. With much less,
        // the tours can agree on a poor route.
        if number == 6 {
            let trip = instance
                .solve(Duration::from_secs(6), 0, Some(1), go)
                .unwrap();
            assert!(
                trip.cost < optimum + 1.0,
                "{} instead of {optimum}",
                trip.cost
            );
        }
    }
    assert!(missed.len() <= 2, "{missed:?}");
}

fn random_instance(cities: usize, endpoints: EndpointMode) -> Instance {
    let mut random = Random(5);
    let xy = (0..cities).map(|_| [random.up_to(1e3), random.up_to(1e3)]);
    Instance::from_coordinates(xy.collect(), Metric::Euclidean, endpoints).unwrap()
}

#[test]
fn uses_the_time_budget_and_no_more() {
    for endpoints in ENDPOINT_MODES {
        let instance = random_instance(1_000, endpoints);
        let budget = Duration::from_millis(500);
        let began = Instant::now();
        instance
            .solve(budget, 0, None, &AtomicBool::new(false))
            .unwrap();
        let time = began.elapsed();
        // Leaves room for slow machines.
        assert!(time >= budget && time < 3 * budget, "took {time:?}");
    }
}

#[test]
fn returns_the_starting_tour_if_there_is_no_time_for_more() {
    for endpoints in ENDPOINT_MODES {
        let instance = random_instance(1_000, endpoints);
        let start = instance.greedy_edge_matching(&AtomicBool::new(false));
        assert!(solve(&instance) == start);
    }
}

/// Nothing can be improved here, but the kicks still have to end.
#[test]
fn many_cities_in_one_place_end_in_time() {
    for endpoints in ENDPOINT_MODES {
        let xy = vec![[1.0, 2.0]; 5_000];
        let instance = Instance::from_coordinates(xy, Metric::Euclidean, endpoints).unwrap();
        let budget = Duration::from_millis(200);
        let trip = instance.solve(budget, 0, None, &AtomicBool::new(false));
        assert_eq!(trip.unwrap().cost, 0.0);
    }
}

/// Coordinates and the matrix that goes with them.
fn both_kinds(xy: &[[f64; 2]], endpoints: EndpointMode) -> [Instance; 2] {
    let distance = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let matrix = xy.iter().flat_map(|a| xy.iter().map(|b| distance(a, b)));
    [
        Instance::from_coordinates(xy.to_vec(), Metric::Euclidean, endpoints).unwrap(),
        Instance::from_matrix(matrix.collect(), endpoints).unwrap(),
    ]
}

/// 40 cities in random order at the whole numbers from 0 to 39. A path goes to one end of the line
/// first, then to the other one, and then back to its own end.
#[test]
fn finds_the_best_path_on_a_line() {
    let x = |city: usize| (city * 7 % 40) as f64;
    let xy: Vec<_> = (0..40).map(|city| [3.0 * x(city), 4.0 * x(city)]).collect();
    let to_an_end = |x: f64| x.min(39.0 - x);
    let mut modes = vec![(EndpointMode::FreeEnds, 39.0)];
    // City 17 is next to city 0, and 39 is the last city.
    for start in [0, 17, 39, 5] {
        modes.push((
            EndpointMode::FixedStart { start },
            39.0 + to_an_end(x(start)),
        ));
        for end in [23, 39, 0, 17] {
            if start != end {
                let (first, last) = (x(start).min(x(end)), x(start).max(x(end)));
                modes.push((
                    EndpointMode::FixedStartAndEnd { start, end },
                    39.0 + first + (39.0 - last),
                ));
            }
        }
    }
    for (endpoints, steps) in modes {
        for instance in both_kinds(&xy, endpoints) {
            let trip = instance.search(Limit::Kicks(300), 0, Some(1), &AtomicBool::new(false));
            assert_close(trip.unwrap().cost, 5.0 * steps, &format!("{endpoints:?}"));
        }
    }
}

/// A path between two cities in one place has to go all the way around.
#[test]
fn start_and_end_may_be_in_the_same_place() {
    let angle = |city: usize| (city * 7 % 30) as f64 / 30.0 * std::f64::consts::TAU;
    let mut xy: Vec<_> = (0..30)
        .map(|city| [angle(city).cos(), angle(city).sin()])
        .collect();
    xy.push(xy[0]);
    let around = 60.0 * (std::f64::consts::PI / 30.0).sin();
    for (start, end) in [(0, 30), (30, 0)] {
        let endpoints = EndpointMode::FixedStartAndEnd { start, end };
        for instance in both_kinds(&xy, endpoints) {
            let trip = instance.search(Limit::Kicks(300), 0, Some(1), &AtomicBool::new(false));
            let trip = trip.unwrap();
            assert_eq!([trip.order[0], trip.order[30]], [start, end]);
            assert!((trip.cost - around).abs() < 1e-12, "{}", trip.cost);
        }
    }
}

/// Nobody travels from the end back to the start, so it does not matter what that costs. The rest
/// goes from whole numbers up to the largest costs there may be.
#[test]
fn finds_the_best_path_whatever_the_way_back_and_the_unit_cost() {
    let mut random = Random(3);
    let (start, end) = (4, 11);
    for repeat in 0..5 {
        let cities = 15;
        let mut costs = vec![0.0; cities * cities];
        for a in 0..cities {
            for b in 0..a {
                let cost = 1.0 + random.whole(1_000);
                (costs[a * cities + b], costs[b * cities + a]) = (cost, cost);
            }
        }
        let endpoints = EndpointMode::FixedStartAndEnd { start, end };
        let path = |unit: f64, way_back: f64| {
            let mut costs: Vec<_> = costs.iter().map(|cost| cost * unit).collect();
            costs[start * cities + end] = way_back;
            costs[end * cities + start] = way_back;
            let instance = Instance::from_matrix(costs, endpoints).unwrap();
            let trip = instance.search(Limit::Kicks(500), 0, Some(1), &AtomicBool::new(false));
            let AnyCosts::Symmetric(costs) = &instance.costs else {
                unreachable!()
            };
            (trip.unwrap(), instance.trip(best_order(costs, endpoints)))
        };
        // If anything costs more, the total may overflow, and the instance is rejected.
        let largest = f64::MAX / 15.001;
        let (expected, best) = path(1.0, 1.0);
        assert_eq!(expected.cost, best.cost, "repeat {repeat}");
        for way_back in [0.0, 1e9, 1e18, largest] {
            assert_eq!(path(1.0, way_back).0, expected, "{way_back}");
        }
        let huge = 2f64.powi(1_010);
        for way_back in [0.0, largest] {
            let (found, best) = path(huge, way_back);
            assert_eq!(found.order, expected.order);
            assert_eq!(found.cost, best.cost);
        }
    }
}

/// A power of two changes no digit, so the search has to find the same order.
#[test]
fn the_unit_of_coordinates_does_not_matter() {
    let mut random = Random(9);
    let xy: Vec<_> = (0..100)
        .map(|_| [random.up_to(1.0), random.up_to(1.0)])
        .collect();
    for endpoints in ENDPOINT_MODES {
        let order = |unit: f64| {
            let xy = xy.iter().map(|city| city.map(|x| x * unit)).collect();
            let instance = Instance::from_coordinates(xy, Metric::Euclidean, endpoints).unwrap();
            let trip = instance.search(Limit::Kicks(300), 0, Some(1), &AtomicBool::new(false));
            trip.unwrap().order
        };
        for power in [-400, 500] {
            assert_eq!(order(2f64.powi(power)), order(1.0), "{endpoints:?}");
        }
    }
}

/// Every step from a city to the next one costs 1, and everything else 10. The cities are numbered in
/// random order.
#[test]
fn finds_the_way_around_a_one_way_circle() {
    let place = |city: usize| city * 7 % 100;
    let costs = (0..100 * 100).map(|arc| {
        let steps = (place(arc % 100) + 100 - place(arc / 100)) % 100;
        if steps == 1 { 1.0 } else { 10.0 }
    });
    let costs: Vec<_> = costs.collect();
    // Going on by one step of the circle each time: 43 * 7 = 301 = 1 modulo 100. City 97 is one step
    // before city 40.
    for (endpoints, steps) in [
        (EndpointMode::RoundTrip, 100.0),
        (EndpointMode::FixedStartAndEnd { start: 40, end: 97 }, 99.0),
        (EndpointMode::FixedStart { start: 40 }, 99.0),
        (EndpointMode::FreeEnds, 99.0),
    ] {
        let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
        let budget = Duration::from_millis(100);
        let trip = instance.solve(budget, 0, None, &AtomicBool::new(false));
        let trip = trip.unwrap();
        assert_eq!(trip.cost, steps, "{endpoints:?}");
        let first = match endpoints {
            EndpointMode::RoundTrip => 0,
            EndpointMode::FreeEnds => trip.order[0],
            _ => 40,
        };
        let around = (0..100).map(|i| (first + i * 43) % 100);
        assert!(trip.order.into_iter().eq(around), "{endpoints:?}");
    }
}

/// Half of the cities lie in clusters, so there are long edges too.
fn large_instance(cities: usize, metric: Metric, endpoints: EndpointMode) -> Instance {
    let mut random = Random(5);
    let centers = [0; 20].map(|_| [0; 2].map(|_| random.up_to(1e6)));
    let xy = (0..cities).map(|city| match city % 40 {
        cluster @ 0..20 => centers[cluster].map(|center| center + random.up_to(1e4)),
        _ => [0; 2].map(|_| random.up_to(1e6)),
    });
    Instance::from_coordinates(xy.collect(), metric, endpoints).unwrap()
}

#[test]
fn several_threads_find_a_better_tour_with_as_many_kicks_each() {
    let instance = large_instance(10_000, Metric::Rounded, EndpointMode::RoundTrip);
    let [one, three] = [1, 3].map(|threads| {
        let limit = Limit::Kicks(2_000);
        let trip = instance.search(limit, 1, Some(threads), &AtomicBool::new(false));
        let trip = trip.unwrap();
        let mut cities = trip.order;
        cities.sort_unstable();
        assert!(cities.into_iter().eq(0..10_000), "{threads} threads");
        trip.cost
    });
    assert!(three < one, "{three} with 3 threads, {one} with 1");
}

#[test]
fn several_threads_find_valid_paths() {
    for endpoints in &ENDPOINT_MODES[1..] {
        let instance = large_instance(10_000, Metric::Rounded, *endpoints);
        let trip = instance.search(Limit::Kicks(100), 1, Some(3), &AtomicBool::new(false));
        let mut cities = trip.unwrap().order;
        let ends = [cities[0], cities[9_999]];
        match *endpoints {
            EndpointMode::FixedStartAndEnd { start, end } => assert_eq!(ends, [start, end]),
            EndpointMode::FixedStart { start } => assert_eq!(ends[0], start),
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
        }
        cities.sort_unstable();
        assert!(cities.into_iter().eq(0..10_000), "{endpoints:?}");
    }
}

#[test]
fn every_instance_uses_several_threads() {
    let logical = thread::available_parallelism().unwrap().get();
    let round_trip = EndpointMode::RoundTrip;
    let [small, large] =
        [100, 10_000].map(|cities| large_instance(cities, Metric::Euclidean, round_trip));
    let [symmetric, asymmetric] = [1.0, 2.0].map(|cost| {
        let mut costs = vec![1.0; 20 * 20];
        costs[1] = cost;
        Instance::from_matrix(costs, round_trip).unwrap()
    });
    for instance in [small, large, symmetric, asymmetric] {
        assert_eq!(
            [1, logical, logical + 1, usize::MAX].map(|n| instance.threads(Some(n))),
            [1, logical, logical, logical]
        );
        let by_default = instance.threads(None);
        assert_eq!(by_default, logical.min(num_cpus::get_physical()));
    }
}

/// Only on average, because after the first round, all threads go on from another tour than one alone.
#[test]
fn several_threads_are_better_on_small_instances() {
    if thread::available_parallelism().unwrap().get() == 1 {
        return;
    }
    let mut random = Random(3);
    let xy: Vec<_> = (0..200)
        .map(|_| [0; 2].map(|_| random.up_to(1e6)))
        .collect();
    let distances = |detour: f64, random: &mut Random| {
        let arcs = xy.iter().flat_map(|a| xy.iter().map(move |b| (a, b)));
        let arcs = arcs.map(|(a, b)| (a[0] - b[0]).hypot(a[1] - b[1]));
        arcs.map(|cost| cost * (1.0 + random.up_to(detour)))
            .collect::<Vec<_>>()
    };
    let [symmetric, asymmetric] = [0.0, 1.0].map(|detour| distances(detour, &mut random));
    let mut totals = [[0.0; 2]; 3];
    for endpoints in ENDPOINT_MODES {
        for (number, (kind, instance)) in [
            (
                "coordinates",
                Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints),
            ),
            (
                "symmetric",
                Instance::from_matrix(symmetric.clone(), endpoints),
            ),
            (
                "asymmetric",
                Instance::from_matrix(asymmetric.clone(), endpoints),
            ),
        ]
        .into_iter()
        .enumerate()
        {
            let instance = instance.unwrap();
            for seed in 0..5 {
                let [one, two, again] = [1, 2, 2].map(|threads| {
                    let limit = Limit::Kicks(200);
                    let trip = instance.search(limit, seed, Some(threads), &AtomicBool::new(false));
                    let trip = trip.unwrap();
                    let mut cities = trip.order.clone();
                    cities.sort_unstable();
                    assert!(cities.into_iter().eq(0..200), "{kind}, {endpoints:?}");
                    trip
                });
                assert_eq!(two, again, "{kind}, {endpoints:?}");
                totals[number][0] += one.cost;
                totals[number][1] += two.cost;
            }
        }
    }
    assert!(totals.iter().all(|[one, two]| two < one), "{totals:?}");
}

#[test]
fn stops_during_the_search() {
    for endpoints in ENDPOINT_MODES {
        let instance = random_instance(1_000, endpoints);
        let stop = AtomicBool::new(false);
        let result = thread::scope(|scope| {
            let search = scope.spawn(|| instance.solve(Duration::MAX, 0, None, &stop));
            thread::sleep(Duration::from_millis(500));
            stop.store(true, Ordering::Relaxed);
            search.join().unwrap()
        });
        assert_eq!(result, Err(Error::Stopped));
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

/// A matrix with different costs in both directions, and a symmetric one.
fn random_matrices(cities: usize) -> [Vec<f64>; 2] {
    let mut random = Random(32);
    let costs: Vec<f64> = (0..cities * cities)
        .map(|_| 1.0 + random.whole(1_000_000))
        .collect();
    let symmetric = (0..cities * cities)
        .map(|at| costs[(at / cities).min(at % cities) * cities + (at / cities).max(at % cities)])
        .collect();
    [costs, symmetric]
}

/// The best of three short runs on one thread, so that a busy computer does not fail a test.
fn best_of_three(instance: &Instance, budget: Duration) -> f64 {
    let stop = &AtomicBool::new(false);
    let cost = |seed| instance.solve(budget, seed, Some(1), stop).unwrap().cost;
    (0..3).map(cost).fold(f64::INFINITY, f64::min)
}

/// Ticket 32. Preparing a large matrix well takes longer than a short budget, which must not leave the
/// first tour unimproved.
#[test]
fn improves_a_large_matrix_even_if_the_time_is_short() {
    let cities = 5000;
    for costs in random_matrices(cities) {
        let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
        let stop = &AtomicBool::new(false);
        let first = instance.greedy_edge_matching(stop).unwrap().cost;
        let budget = Duration::from_millis(550);
        let cost = best_of_three(&instance, budget);
        assert!(cost < 0.8 * first, "{cost} is not well below {first}");
    }
}

/// The same short way to search must keep to the ends of paths.
#[test]
fn keeps_the_ends_of_paths_over_a_large_matrix_if_the_time_is_short() {
    let cities = 1000;
    for costs in random_matrices(cities) {
        for endpoints in ENDPOINT_MODES {
            let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
            let budget = Duration::from_millis(20);
            let trip = instance.solve(budget, 0, Some(1), &AtomicBool::new(false));
            let order = trip.unwrap().order;
            let mut visited = order.clone();
            visited.sort_unstable();
            assert!(visited.into_iter().eq(0..cities), "{endpoints:?}");
            match endpoints {
                EndpointMode::FixedStartAndEnd { start, end } => {
                    assert_eq!([order[0], order[cities - 1]], [start, end]);
                }
                EndpointMode::FixedStart { start } => assert_eq!(order[0], start),
                EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
            }
        }
    }
}

/// Ticket 34. Preparing the second search of a large matrix took so long that a few seconds more gave a longer
/// tour. Like driving times, the costs here are a little longer in one direction than in the other.
#[test]
fn improves_a_large_matrix_right_after_preparing_it() {
    let cities = 5000;
    let mut random = Random(34);
    let places: Vec<_> = (0..cities)
        .map(|_| [0; 2].map(|_| random.up_to(1e5)))
        .collect();
    let mut costs = Vec::with_capacity(cities * cities);
    for [x, y] in &places {
        for [u, v] in &places {
            costs.push(((x - u).hypot(y - v) * (1.0 + random.up_to(0.05))).round());
        }
    }
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    let stop = &AtomicBool::new(false);
    let first = instance.greedy_edge_matching(stop).unwrap().cost;
    let budget = Duration::from_millis(700);
    let cost = best_of_three(&instance, budget);
    assert!(cost < 0.92 * first, "{cost} is not well below {first}");
}
