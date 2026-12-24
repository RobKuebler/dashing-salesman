use std::cell::Cell;
use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, for_each_case};
use super::lower_bound::random_places;
use crate::branch_and_bound::Until;
use crate::costs::{AnyCosts, Costs, with_costs};
use crate::watch::Limit;
use crate::{EndpointMode, Error, ExactTrip, Instance, Metric, Trip};

static GO: AtomicBool = AtomicBool::new(false);

/// Improves on a tour without a time budget, but splits at most `parts` parts.
fn improve(instance: &Instance, start: Trip, parts: usize) -> ExactTrip {
    let until = Until {
        began: Instant::now(),
        budget: Duration::MAX,
        parts,
    };
    instance.prove_optimal(start, until, &GO).unwrap()
}

/// The dearest of many random tours or paths.
fn bad_tour(instance: &Instance, random: &mut Random) -> Trip {
    let tours = (0..20).map(|_| {
        let mut order: Vec<_> = (0..instance.cities()).collect();
        for place in (1..order.len()).rev() {
            order.swap(place, random.whole(place + 1) as usize);
        }
        let (start, end) = match instance.endpoints {
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => (None, None),
            EndpointMode::FixedStart { start } => (Some(start), None),
            EndpointMode::FixedStartAndEnd { start, end } => (Some(start), Some(end)),
        };
        for (city, place) in [(start, 0), (end, instance.cities() - 1)] {
            if let Some(city) = city {
                let now = order.iter().position(|&other| other == city).unwrap();
                order.swap(now, place);
            }
        }
        instance.trip(order)
    });
    tours.max_by(|a, b| a.cost.total_cmp(&b.cost)).unwrap()
}

/// Proves the optimum from a very bad and from an optimal tour, and stops early as well. `solve` finds
/// the optimum by dynamic programming.
fn compare_with_dynamic_programming(instance: &Instance, name: &str) {
    let random = &mut Random(instance.cities() as u64);
    let optimal = instance.solve(Duration::ZERO, 0, None, &GO).unwrap();
    let optimum = optimal.cost;
    let bad = bad_tour(instance, random);
    for (start, parts) in [
        (&bad, usize::MAX),
        (&optimal, usize::MAX),
        (&bad, 0),
        (&bad, 1),
        (&bad, 4),
        (&optimal, 1),
    ] {
        let name = format!("{name}, from {} with {parts} parts", start.cost);
        let result = improve(instance, start.clone(), parts);
        let ExactTrip {
            order,
            cost,
            lower_bound,
            gap_percent,
            proven_optimal,
        } = result;
        assert_eq!(instance.trip(order.clone()), Trip { order, cost }, "{name}");
        // No tolerance: the bound has to allow for its own rounding errors.
        assert!(
            lower_bound <= optimum,
            "{name}: bound {lower_bound}, optimum {optimum}"
        );
        assert!(lower_bound >= 0.0, "{name}: {lower_bound}");
        assert!(cost <= start.cost, "{name}: {cost}");
        assert!(proven_optimal || parts < usize::MAX, "{name}");
        if proven_optimal {
            // Dynamic programming adds up the same costs in another order.
            let tolerance = 1e-9 + 1e-14;
            assert!(
                cost - tolerance * cost <= optimum,
                "{name}: {cost}, but {optimum} is possible"
            );
            assert!(lower_bound >= cost - 1.000_001e-9 * cost, "{name}");
        }
        if cost == 0.0 {
            assert_eq!(gap_percent, 0.0, "{name}");
        } else {
            let expected = 100.0 * (cost / lower_bound - 1.0);
            let close = (gap_percent - expected).abs() <= 1e-9 * (1.0 + expected.abs());
            assert!(close || gap_percent == expected, "{name}: {gap_percent}");
        }
    }
}

/// Euclidean distances do not count, even if they happen to be whole numbers.
fn has_whole_costs(case: &Case) -> bool {
    if matches!(case.instance.costs, AnyCosts::Euclidean(_)) {
        return false;
    }
    let mut costs = case.costs.iter().flatten();
    costs.all(|cost| cost.is_nan() || cost.fract() == 0.0)
}

fn proves_the_same_optimum_as_dynamic_programming(
    sizes: RangeInclusive<usize>,
    symmetric: bool,
    paths: bool,
) {
    for_each_case(sizes, |case| {
        let is_path = case.endpoints != EndpointMode::RoundTrip;
        if (case.instance.symmetric(), is_path) != (symmetric, paths) {
            return;
        }
        compare_with_dynamic_programming(&case.instance, &case.name);
        let result = case.instance.solve_exact(None, &GO).unwrap();
        assert!(result.proven_optimal, "{}", case.name);
        if has_whole_costs(case) {
            assert_eq!(result.lower_bound, result.cost, "{}", case.name);
            assert_eq!(result.gap_percent, 0.0, "{}", case.name);
        }
        let ExactTrip { order, cost, .. } = result;
        case.check(&Trip { order, cost });
    });
}

#[test]
fn proves_the_same_optimum_for_symmetric_round_trips() {
    proves_the_same_optimum_as_dynamic_programming(1..=9, true, false);
}

#[test]
fn proves_the_same_optimum_for_asymmetric_round_trips() {
    proves_the_same_optimum_as_dynamic_programming(1..=7, false, false);
}

#[test]
fn proves_the_same_optimum_for_symmetric_paths() {
    proves_the_same_optimum_as_dynamic_programming(1..=7, true, true);
}

#[test]
fn proves_the_same_optimum_for_asymmetric_paths() {
    proves_the_same_optimum_as_dynamic_programming(1..=7, false, true);
}

/// With so many cities, the root begins without some of the edges.
#[test]
fn proves_the_same_optimum_for_a_few_more_cities_and_symmetric_round_trips() {
    for_each_case(13..=13, |case| {
        if case.endpoints == EndpointMode::RoundTrip && case.instance.symmetric() {
            compare_with_dynamic_programming(&case.instance, &case.name);
        }
    });
}

#[test]
fn proves_the_same_optimum_for_a_few_more_cities_and_all_kinds() {
    // Every fifth case of the five repeats makes each kind come up once in each endpoint mode.
    let count = Cell::new(0);
    for_each_case(13..=13, |case| {
        count.set(count.get() + 1);
        if count.get() % 5 == 0 {
            compare_with_dynamic_programming(&case.instance, &case.name);
        }
    });
}

/// A symmetric matrix with a cost for each pair of cities.
fn matrix(cities: usize, cost: &mut dyn FnMut(usize, usize) -> f64) -> Instance {
    let mut costs = vec![f64::NAN; cities * cities];
    for (a, b) in (0..cities).flat_map(|a| (0..a).map(move |b| (a, b))) {
        let cost = cost(a, b);
        costs[a * cities + b] = cost;
        costs[b * cities + a] = cost;
    }
    Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap()
}

/// The same with a cost for each direction.
fn asymmetric_matrix(cities: usize, cost: &mut dyn FnMut(usize, usize) -> f64) -> Instance {
    let pairs = (0..cities).flat_map(|a| (0..cities).map(move |b| (a, b)));
    let costs = pairs.map(|(a, b)| if a == b { f64::NAN } else { cost(a, b) });
    Instance::from_matrix(costs.collect(), EndpointMode::RoundTrip).unwrap()
}

const PATHS: [EndpointMode; 3] = [
    EndpointMode::FixedStartAndEnd { start: 2, end: 0 },
    EndpointMode::FixedStart { start: 1 },
    EndpointMode::FreeEnds,
];

fn with_endpoints(instance: &Instance, endpoints: EndpointMode) -> Instance {
    Instance {
        endpoints,
        ..instance.clone()
    }
}

#[test]
fn never_wrong_with_extreme_symmetric_matrices() {
    never_wrong_with_extreme_matrices(4..=9, matrix, &[EndpointMode::RoundTrip; 3]);
}

#[test]
fn never_wrong_with_extreme_asymmetric_matrices() {
    never_wrong_with_extreme_matrices(3..=8, asymmetric_matrix, &[EndpointMode::RoundTrip; 3]);
}

#[test]
fn never_wrong_with_extreme_symmetric_matrices_and_paths() {
    never_wrong_with_extreme_matrices(3..=8, matrix, &PATHS);
}

#[test]
fn never_wrong_with_extreme_asymmetric_matrices_and_paths() {
    never_wrong_with_extreme_matrices(3..=7, asymmetric_matrix, &PATHS);
}

/// Large costs, or those of very different sizes, leave few digits for what matters.
fn never_wrong_with_extreme_matrices(
    sizes: RangeInclusive<usize>,
    matrix: impl Fn(usize, &mut dyn FnMut(usize, usize) -> f64) -> Instance,
    endpoints: &[EndpointMode],
) {
    /// Rounding errors are larger than the differences, so only trying all tours is a proof.
    const HARDLY_DIFFERENT: &str = "whole, hardly different, close to 2^53";
    type Cost = fn(&mut Random, f64) -> f64;
    let kinds: [(&str, Cost); 12] = [
        ("all equal", |_, _| 0.1),
        ("all as large as allowed", |_, largest| largest),
        ("up to the largest", |r, largest| r.up_to(largest)),
        ("tiny", |r, _| r.up_to(1e-310)),
        ("of very different sizes", |r, _| {
            10f64.powf(r.up_to(40.0) - 20.0)
        }),
        ("whole, of very different sizes", |r, _| {
            10f64.powf(r.up_to(15.0)).round()
        }),
        ("whole beyond 2^53", |r, _| r.up_to(1e18).round()),
        ("whole, close to 2^53", |r, _| r.up_to(2e15).round()),
        (HARDLY_DIFFERENT, |r, _| 1e15 + r.whole(3)),
        ("fractional, mostly missing", |r, _| match r.whole(3) {
            0.0 => r.up_to(1.0),
            _ => 1e9,
        }),
        ("whole, many missing at 1e16", |r, _| match r.whole(2) {
            0.0 => r.whole(100),
            _ => 1e16,
        }),
        ("nearly equal", |r, _| 1.0 + r.up_to(1e-9)),
    ];
    for cities in sizes {
        let largest = 0.999 * f64::MAX / cities as f64;
        for (kind, cost) in kinds {
            if kind == HARDLY_DIFFERENT && cities > 7 {
                continue;
            }
            for (seed, &endpoints) in (0..).zip(endpoints) {
                let random = &mut Random((seed << 8) | cities as u64);
                let instance = matrix(cities, &mut |_, _| cost(random, largest));
                let instance = with_endpoints(&instance, endpoints);
                let name = format!("{kind}, {cities} cities, {endpoints:?}, seed {seed}");
                compare_with_dynamic_programming(&instance, &name);
            }
        }
    }
}

#[test]
fn never_wrong_with_extreme_coordinates() {
    let mut random = Random(5);
    for (size, offset) in [
        (1e153, 0.0),
        (1e18, 0.0),
        (3e15, 0.0),
        (1.0, 1e15),
        (0.3, 1e8),
        (1e-160, 0.0),
        (1e-320, 0.0),
    ] {
        for cities in [4, 7, 9] {
            let mut place = || [0; 2].map(|_| offset + random.up_to(size));
            let xy: Vec<_> = (0..cities).map(|_| place()).collect();
            for metric in [Metric::Euclidean, Metric::Rounded, Metric::RoundedUp] {
                let paths = if cities == 7 { &PATHS[..] } else { &[] };
                for &endpoints in [EndpointMode::RoundTrip].iter().chain(paths) {
                    let instance = Instance::from_coordinates(xy.clone(), metric, endpoints);
                    let name = format!("{xy:?}, {metric:?}, {endpoints:?}");
                    compare_with_dynamic_programming(&instance.unwrap(), &name);
                }
            }
        }
    }
}

/// The first tour costs too much for exact sums, but the best one does not.
#[test]
fn proves_whole_costs_exactly_despite_a_huge_first_tour() {
    const CITIES: usize = 8;
    let around = |a: usize, b: usize| a - b == 1 || a - b == CITIES - 1;
    let instance = matrix(CITIES, &mut |a, b| if around(a, b) { 5e8 } else { 1e16 });
    let start = instance.trip(vec![0, 2, 4, 6, 1, 3, 5, 7]);
    assert!(start.cost > 2f64.powi(53));
    let result = improve(&instance, start, usize::MAX);
    assert!(result.proven_optimal);
    assert_eq!((result.cost, result.lower_bound), (4e9, 4e9));
}

/// Whatever the first tour is and wherever the costs come from, there is only one optimum.
#[test]
fn proves_instances_of_30_to_60_cities() {
    for (cities, clusters, metric) in [
        (30, 0, Metric::Euclidean),
        (40, 5, Metric::Rounded),
        (60, 0, Metric::RoundedUp),
    ] {
        let xy = random_places(cities, clusters);
        let from_coordinates =
            Instance::from_coordinates(xy.clone(), metric, EndpointMode::RoundTrip).unwrap();
        let from_matrix = matrix(cities, &mut |a, b| {
            let distance = ((xy[a][0] - xy[b][0]).powi(2) + (xy[a][1] - xy[b][1]).powi(2)).sqrt();
            match metric {
                Metric::Euclidean => distance,
                Metric::Rounded => distance.round(),
                Metric::RoundedUp => distance.ceil(),
            }
        });
        let result = from_coordinates.solve_exact(None, &GO).unwrap();
        let bad = bad_tour(&from_matrix, &mut Random(1));
        for other in [&result, &improve(&from_matrix, bad, usize::MAX)] {
            let name = format!("{cities} cities, {metric:?}: {other:?}");
            assert!(other.proven_optimal, "{name}");
            let tolerance = if metric == Metric::Euclidean {
                1.1e-9 * result.cost
            } else {
                0.0
            };
            assert!((other.cost - result.cost).abs() <= tolerance, "{name}");
            assert!(result.cost - other.lower_bound <= tolerance, "{name}");
        }
    }
}

/// Amounts for leaving and for entering each city change no order, so the optimum is known.
#[test]
fn proves_asymmetric_instances_of_20_to_40_cities() {
    for cities in [20, 30, 40] {
        let random = &mut Random(cities as u64);
        let distances: Vec<_> = (0..cities * cities).map(|_| random.whole(1_000)).collect();
        let distance = |a: usize, b: usize| distances[a.max(b) * cities + a.min(b)];
        let leaving: Vec<_> = (0..cities).map(|_| random.whole(500)).collect();
        let entering: Vec<_> = (0..cities).map(|_| random.whole(500)).collect();
        let symmetric = matrix(cities, &mut |a, b| distance(a, b));
        let asymmetric = asymmetric_matrix(cities, &mut |a, b| {
            distance(a, b) + leaving[a] + entering[b]
        });
        let expected = symmetric.solve_exact(None, &GO).unwrap();
        let more = leaving.iter().chain(&entering).sum::<f64>();
        let bad = bad_tour(&asymmetric, random);
        for result in [
            asymmetric.solve_exact(None, &GO).unwrap(),
            improve(&asymmetric, bad, usize::MAX),
        ] {
            assert!(expected.proven_optimal && result.proven_optimal);
            assert_eq!(result.cost, expected.cost + more, "{cities} cities");
            assert_eq!(result.lower_bound, result.cost, "{cities} cities");
        }
    }
}

/// What the way from the end of a path back to its start costs must not matter. Here it is so much that
/// one billionth of it, or 2^53, would hide how much better the best path is.
#[test]
fn the_way_back_does_not_count_in_paths() {
    const CITIES: usize = 7;
    let endpoints = EndpointMode::FixedStartAndEnd {
        start: 0,
        end: CITIES - 1,
    };
    for symmetric in [true, false] {
        let matrix = if symmetric { matrix } else { asymmetric_matrix };
        for (cheap, dear) in [(0.1, 0.100_01), (1.0, 2.0)] {
            // The best path goes through the cities in order.
            let instance = matrix(CITIES, &mut |a, b| match a.abs_diff(b) {
                1 if a > b && !symmetric => dear,
                1 => cheap,
                6 => 1e17,
                _ => dear,
            });
            let instance = with_endpoints(&instance, endpoints);
            let best = instance.trip((0..CITIES).collect());
            let start = instance.trip(vec![0, 2, 1, 3, 4, 5, 6]);
            assert!(start.cost > best.cost);
            let result = improve(&instance, start, usize::MAX);
            assert!(result.proven_optimal);
            assert_eq!((&result.order, result.cost), (&best.order, best.cost));
            assert!(result.lower_bound <= best.cost);
            if cheap == 1.0 {
                assert_eq!(result.lower_bound, best.cost);
                assert_eq!(result.gap_percent, 0.0);
            } else {
                assert!(result.gap_percent < 1.1e-7, "{}", result.gap_percent);
            }
        }
    }
}

/// If only a cost that no path pays is fractional, the proof is the one for whole numbers.
#[test]
fn a_fractional_cost_that_no_path_pays_does_not_count() {
    const CITIES: usize = 5;
    let last = CITIES - 1;
    let both = EndpointMode::FixedStartAndEnd {
        start: 0,
        end: last,
    };
    let start = EndpointMode::FixedStart { start: 0 };
    type Unpaid = fn(usize, usize) -> bool;
    let unpaid: [(&str, bool, EndpointMode, Unpaid); 5] = [
        ("between the ends", true, both, |a, b| a.abs_diff(b) == 4),
        ("into the start", false, both, |_, b| b == 0),
        ("out of the end", false, both, |a, _| a == 4),
        ("from start to end", false, both, |a, b| (a, b) == (0, 4)),
        ("into the only fixed end", false, start, |_, b| b == 0),
    ];
    for (kind, symmetric, endpoints, unpaid) in unpaid {
        let matrix = if symmetric { matrix } else { asymmetric_matrix };
        let costs = matrix(CITIES, &mut |a, b| if unpaid(a, b) { 0.5 } else { 1.0 });
        let path = with_endpoints(&costs, endpoints);
        assert_eq!(path.symmetric(), symmetric, "{kind}");
        let result = path.solve_exact(None, &GO).unwrap();
        assert_eq!((result.cost, result.lower_bound), (4.0, 4.0), "{kind}");
        assert!(result.proven_optimal && result.gap_percent == 0.0, "{kind}");
    }
    // Here the same cost is paid.
    let costs = asymmetric_matrix(2, &mut |a, _| if a == 0 { 0.5 } else { 1.0 });
    let path = with_endpoints(&costs, EndpointMode::FixedStartAndEnd { start: 0, end: 1 });
    let result = path.solve_exact(None, &GO).unwrap();
    assert_eq!((result.cost, result.lower_bound), (0.5, 0.5));
    assert!(path.lower_bound(&GO).unwrap() <= 0.5);
}

/// The round trip that costs as much as the best path, written as an asymmetric matrix without a locked
/// edge. Only two free ends need a dummy city.
fn as_round_trip(costs: &Instance, endpoints: EndpointMode) -> Instance {
    let cost = |a, b| with_costs!(&costs.costs, costs => costs.cost(a, b));
    let cities = costs.cities();
    match endpoints {
        EndpointMode::RoundTrip => costs.clone(),
        // One city that is left like the start and entered like the end.
        EndpointMode::FixedStartAndEnd { start, end } => {
            let others = (0..cities).filter(|city| ![start, end].contains(city));
            let others: Vec<_> = others.collect();
            asymmetric_matrix(cities - 1, &mut |a, b| {
                let from = others.get(a).copied().unwrap_or(start);
                cost(from, others.get(b).copied().unwrap_or(end))
            })
        }
        EndpointMode::FixedStart { start } => asymmetric_matrix(cities, &mut |a, b| {
            if b == start { 0.0 } else { cost(a, b) }
        }),
        EndpointMode::FreeEnds => asymmetric_matrix(cities + 1, &mut |a, b| {
            if a.max(b) == cities { 0.0 } else { cost(a, b) }
        }),
    }
}

#[test]
fn proves_paths_of_16_and_25_cities() {
    for (cities, symmetric) in [(16, true), (16, false), (25, true), (25, false)] {
        let random = &mut Random(cities as u64);
        let matrix = if symmetric { matrix } else { asymmetric_matrix };
        let costs = matrix(cities, &mut |_, _| random.whole(1_000));
        for endpoints in PATHS {
            let round_trip = as_round_trip(&costs, endpoints);
            let expected = improve(&round_trip, bad_tour(&round_trip, random), usize::MAX);
            let path = with_endpoints(&costs, endpoints);
            let result = improve(&path, bad_tour(&path, random), usize::MAX);
            let name = format!("{cities} cities, symmetric: {symmetric}, {endpoints:?}");
            assert!(expected.proven_optimal && result.proven_optimal, "{name}");
            assert_eq!(result.cost, expected.cost, "{name}");
            assert_eq!(result.lower_bound, result.cost, "{name}");
        }
    }
}

/// With more than 14 cities, the first path comes from the search and not from dynamic programming.
#[test]
fn proves_asymmetric_paths_from_the_heuristic_start() {
    for cities in [16, 25] {
        let random = &mut Random(100 + cities as u64);
        let costs = asymmetric_matrix(cities, &mut |_, _| random.whole(1_000));
        for endpoints in PATHS {
            let round_trip = as_round_trip(&costs, endpoints);
            let expected = improve(&round_trip, bad_tour(&round_trip, random), usize::MAX);
            let path = with_endpoints(&costs, endpoints);
            let result = path.solve_exact(None, &GO).unwrap();
            let name = format!("{cities} cities, {endpoints:?}");
            assert!(expected.proven_optimal && result.proven_optimal, "{name}");
            assert_eq!(result.cost, expected.cost, "{name}");
            assert_eq!(result.lower_bound, result.cost, "{name}");
        }
    }
}

/// Even without any time, there is a bound that is not far off.
#[test]
fn returns_a_tour_a_bound_and_the_gap_if_the_time_runs_out() {
    let xy = random_places(200, 0);
    let instance =
        Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip).unwrap();
    let good = instance.search(Limit::Kicks(2_000), 1, Some(1), &GO);
    let good = good.unwrap().cost;
    for milliseconds in [0, 300] {
        let budget = Duration::from_millis(milliseconds);
        let began = Instant::now();
        let result = instance.solve_exact(Some(budget), &GO).unwrap();
        let took = began.elapsed();
        assert!(took >= budget && took < Duration::from_secs(5), "{took:?}");
        let ExactTrip {
            order,
            cost,
            lower_bound,
            gap_percent,
            proven_optimal,
        } = result;
        assert_eq!(instance.trip(order.clone()), Trip { order, cost });
        assert!(!proven_optimal);
        assert!(
            0.6 * good < lower_bound && lower_bound <= good,
            "{lower_bound}"
        );
        assert_eq!(gap_percent, (cost - lower_bound) / lower_bound * 100.0);
    }
}

/// So many edges could belong to a better tour than a very bad one that there is no point in going on.
#[test]
fn stops_after_the_root_if_too_many_edges_remain() {
    let xy = random_places(700, 0);
    let instance =
        Instance::from_coordinates(xy, Metric::Rounded, EndpointMode::RoundTrip).unwrap();
    let bad = bad_tour(&instance, &mut Random(1));
    let result = improve(&instance, bad.clone(), usize::MAX);
    assert_eq!((result.order, result.cost), (bad.order, bad.cost));
    assert!(!result.proven_optimal);
    // The bound of `lower_bound` comes from the same rounds.
    assert_eq!(result.lower_bound, instance.lower_bound(&GO).unwrap());
}

#[test]
fn stops_when_told_to() {
    // Far too many for a proof within a second.
    let xy = random_places(300, 0);
    let instance =
        Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip).unwrap();
    assert_eq!(
        instance.solve_exact(None, &AtomicBool::new(true)),
        Err(Error::Stopped)
    );
    // In the search for the first tour, and later.
    for after in [50, 1_000].map(Duration::from_millis) {
        let stop = AtomicBool::new(false);
        thread::scope(|scope| {
            let call = scope.spawn(|| instance.solve_exact(None, &stop));
            thread::sleep(after);
            stop.store(true, Ordering::Relaxed);
            let stopped = Instant::now();
            assert_eq!(call.join().unwrap(), Err(Error::Stopped));
            assert!(stopped.elapsed() < Duration::from_millis(500));
        });
    }
}

#[test]
fn the_gap_is_relative_to_the_lower_bound() {
    let gap = |cost, lower_bound| {
        let order = vec![0, 1];
        ExactTrip::new(Trip { order, cost }, lower_bound, false).gap_percent
    };
    assert_eq!(gap(120.0, 100.0), 20.0);
    assert_eq!(gap(100.0, 100.0), 0.0);
    assert_eq!(gap(0.0, 0.0), 0.0);
    assert_eq!(gap(5.0, 0.0), f64::INFINITY);
}
