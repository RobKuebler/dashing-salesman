use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::cases::{Random, for_each_case};
use crate::city_prices::{SparseGraph, Tree};
use crate::costs::{AnyCosts, Coordinates, Costs, Rounding};
use crate::kd_tree::KdTree;
use crate::lower_bound::{Check, NearCheck};
use crate::matrix_lower_bound::RowCheck;
use crate::watch::Limit;
use crate::{EndpointMode, Error, Instance, Metric};

static GO: AtomicBool = AtomicBool::new(false);

const METRICS: [Metric; 3] = [Metric::Euclidean, Metric::Rounded, Metric::RoundedUp];

/// The bound of an instance with few cities, after checking it against the optimum, which `solve`
/// finds by dynamic programming. There is no tolerance: the bound has to allow for its own rounding
/// errors.
fn checked_bound(instance: &Instance, name: &str) -> f64 {
    let bound = instance.lower_bound(&GO).unwrap();
    let optimum = instance.solve(Duration::ZERO, 0, None, &GO).unwrap().cost;
    assert!(bound >= 0.0, "{name}: {bound}");
    assert!(bound <= optimum, "{name}: {bound} > {optimum}");
    bound
}

#[test]
fn never_above_the_optimum() {
    for_each_case(1..=11, |case| {
        checked_bound(&case.instance, &case.name);
    });
}

/// Far from the origin, coordinates have few digits left for the distances. Squares of tiny
/// distances run out of digits as well, and those of huge ones come close to the largest number.
#[test]
fn never_above_the_optimum_with_extreme_coordinates() {
    let mut random = Random(5);
    for (size, offset) in [
        (1e153, 0.0),
        (1e18, 0.0),
        (3e15, 0.0),
        (1.0, 1e15),
        (0.3, 1e8),
        (1e-3, 0.0),
        (1e-160, 0.0),
        (1e-170, 0.0),
        (1e-320, 0.0),
    ] {
        for cities in [2, 3, 4, 7, 10] {
            let mut place = || [0; 2].map(|_| offset + random.up_to(size));
            let xy: Vec<_> = (0..cities).map(|_| place()).collect();
            for metric in METRICS {
                for endpoints in [
                    EndpointMode::RoundTrip,
                    EndpointMode::FixedStartAndEnd { start: 1, end: 0 },
                    EndpointMode::FixedStart { start: 1 },
                    EndpointMode::FreeEnds,
                ] {
                    let instance = Instance::from_coordinates(xy.clone(), metric, endpoints);
                    let name = format!("{xy:?}, {metric:?}, {endpoints:?}");
                    checked_bound(&instance.unwrap(), &name);
                }
            }
        }
    }
}

/// With so few cities, there is only one trip or the bound finds the best one.
#[test]
fn is_the_optimum_with_up_to_three_cities() {
    for_each_case(1..=3, |case| {
        let few = case.costs.len() < 3 || case.endpoints == EndpointMode::RoundTrip;
        let bound = checked_bound(&case.instance, &case.name);
        if !few || !case.instance.symmetric() {
            return;
        }
        let optimum = case.brute_force();
        // Rounding up makes up for the margin.
        let mut costs = case.costs.iter().flatten();
        let whole = costs.all(|cost| cost.is_nan() || cost.fract() == 0.0);
        let whole = whole && !matches!(case.instance.costs, AnyCosts::Euclidean(_));
        let margin = if whole { 0.0 } else { 1e-12 * optimum };
        assert!(bound >= optimum - margin, "{}: {bound}", case.name);
    });
}

fn with_check(instance: &Instance, test: impl FnOnce(&dyn AnyCheck)) {
    fn check<R: Rounding>(costs: &Coordinates<R>, test: impl FnOnce(&dyn AnyCheck)) {
        test(&NearCheck {
            costs,
            near: &KdTree::new(&costs.xy),
            stop: &GO,
        });
    }
    match &instance.costs {
        AnyCosts::Euclidean(costs) => check(costs, test),
        AnyCosts::Rounded(costs) => check(costs, test),
        AnyCosts::RoundedUp(costs) => check(costs, test),
        AnyCosts::Symmetric(costs) => test(&RowCheck {
            costs,
            whole: false,
            stop: &GO,
        }),
        AnyCosts::Asymmetric(costs) => test(&RowCheck {
            costs,
            whole: false,
            stop: &GO,
        }),
    }
}

/// The check of all pairs for any kind of costs.
trait AnyCheck {
    fn symmetric(&self) -> bool;
    fn missing(&self, tree: &Tree, prices: &[f64]) -> Vec<[usize; 2]>;
    fn bound(&self, graph: &mut SparseGraph, endpoints: EndpointMode, prices: &[f64]) -> f64;
    fn add(&self, graph: &mut SparseGraph, pair: [usize; 2]);
    fn priced(&self, prices: &[f64], pair: [usize; 2]) -> f64;
}

impl<K: Check> AnyCheck for K {
    fn symmetric(&self) -> bool {
        K::Costs::SYMMETRIC
    }

    fn missing(&self, tree: &Tree, prices: &[f64]) -> Vec<[usize; 2]> {
        let missing = self.missing(tree, prices).unwrap();
        missing
            .iter()
            .map(|pair| pair.map(|city| city as usize))
            .collect()
    }

    fn bound(&self, graph: &mut SparseGraph, endpoints: EndpointMode, prices: &[f64]) -> f64 {
        self.bound(graph, endpoints, prices).unwrap()
    }

    fn add(&self, graph: &mut SparseGraph, [a, b]: [usize; 2]) {
        graph.add(self.costs(), a, b);
    }

    fn priced(&self, prices: &[f64], [a, b]: [usize; 2]) -> f64 {
        let entering = prices.len() - self.costs().cities();
        self.costs().cost(a, b) + (prices[a] + prices[entering + b])
    }
}

impl dyn AnyCheck + '_ {
    /// All pairs, in both directions if these may cost differently.
    fn pairs(&self, cities: usize) -> impl Iterator<Item = [usize; 2]> {
        let both = !self.symmetric();
        let pairs = (0..cities).flat_map(move |a| (0..cities).map(move |b| [a, b]));
        pairs.filter(move |[a, b]| b < a || (both && a != b))
    }

    /// Prices up to `size`, separate for leaving and entering if directions matter.
    fn random_prices(&self, cities: usize, size: f64, whole: bool) -> Vec<f64> {
        let mut random = Random(cities as u64);
        let kinds = if self.symmetric() { 1 } else { 2 };
        let prices = (0..kinds * cities).map(|_| random.up_to(2.0 * size) - size);
        prices.map(|p| if whole { p.floor() } else { p }).collect()
    }

    fn graph(&self, mut graph: SparseGraph, edges: &[[usize; 2]]) -> SparseGraph {
        if !self.symmetric() {
            graph = graph.with_directions();
        }
        edges.iter().for_each(|&edge| self.add(&mut graph, edge));
        graph
    }
}

/// Which pairs are cheaper than the dearest edge between them in the tree, found by building the
/// tree again and joining whole groups.
fn missing_directly(
    check: &dyn AnyCheck,
    cities: usize,
    prices: &[f64],
    mut edges: Vec<[usize; 2]>,
) -> Vec<[usize; 2]> {
    let priced = |pair| check.priced(prices, pair);
    edges.sort_by(|&a, &b| priced(a).total_cmp(&priced(b)));
    let mut group: Vec<_> = (0..cities).collect();
    let mut missing = Vec::new();
    let mut join = |[a, b]: [usize; 2], cost: f64, group: &mut Vec<usize>| {
        let (one, other) = (group[a], group[b]);
        if one == other {
            return;
        }
        missing.extend(check.pairs(cities).filter(|&[x, y]| {
            let joined = [group[x], group[y]];
            (joined == [one, other] || joined == [other, one]) && priced([x, y]) < cost
        }));
        let others = group.iter_mut().filter(|g| **g == other);
        others.for_each(|g| *g = one);
    };
    for edge in edges {
        join(edge, priced(edge), &mut group);
    }
    // Between parts that no edge joins, every pair is missing.
    for city in 1..cities {
        join([0, city], f64::INFINITY, &mut group);
    }
    missing
}

/// Compares the check of all pairs with looking at each of them. It need not name every missing pair
/// at once, but for each one at least one that is as cheap and has an end in common, or five others
/// of the same city. Returns whether any was missing.
fn compare_with_every_pair(
    check: &dyn AnyCheck,
    cities: usize,
    prices: &[f64],
    edges: Vec<[usize; 2]>,
    name: &str,
) -> bool {
    let mut graph = check.graph(SparseGraph::new(cities), &edges);
    let found = check.missing(&graph.cheapest_tree(prices), prices);
    let expected = missing_directly(check, cities, prices, edges);
    for &[a, b] in &found {
        let either_way = check.symmetric() && expected.contains(&[b, a]);
        let missing = expected.contains(&[a, b]) || either_way;
        assert!(missing, "{name}: {a} to {b} is not missing");
    }
    for &pair in &expected {
        let cost = check.priced(prices, pair);
        let covers =
            |other: &[usize; 2]| pair.contains(&other[0]) && check.priced(prices, *other) <= cost;
        let five = |city: &usize| found.iter().filter(|other| other[0] == *city).count() == 5;
        assert!(
            found.iter().any(covers) || pair.iter().any(five),
            "{name}: {pair:?} is missing"
        );
    }
    !expected.is_empty()
}

#[test]
fn the_check_finds_the_same_as_looking_at_every_pair() {
    // With and without missing pairs.
    let seen = [Cell::new(0), Cell::new(0)];
    let test = |instance: &Instance, shares: &[f64], name: &str| {
        with_check(instance, |check| {
            let cities = instance.cities();
            let mut random = Random(cities as u64);
            // Large prices leave few digits for the costs. Whole ones give many ties.
            for size in [0.0, 1.0, 100.0, 1e14] {
                let prices = check.random_prices(cities, size, true);
                for &share in shares {
                    let pairs = check.pairs(cities);
                    let edges = pairs.filter(|_| random.up_to(1.0) < share).collect();
                    let name = format!("{name}, prices {size}, {share} of the edges");
                    let missing = compare_with_every_pair(check, cities, &prices, edges, &name);
                    let seen = &seen[usize::from(missing)];
                    seen.set(seen.get() + 1);
                }
            }
        });
    };
    for_each_case(16..=16, |case| {
        test(&case.instance, &[0.05, 0.3, 0.95], &case.name)
    });
    // So many that boxes within boxes are skipped.
    for metric in METRICS {
        let xy = random_places(150, 5);
        let instance = Instance::from_coordinates(xy, metric, EndpointMode::RoundTrip);
        let name = format!("150 cities in clusters, {metric:?}");
        test(&instance.unwrap(), &[0.02, 0.9, 1.0], &name);
    }
    let seen = seen.map(|count| count.get());
    assert!(seen.iter().all(|&count| count > 100), "{seen:?}");
}

/// Even then no other edge may be forgotten. The bounds of random prices are bad, but valid.
#[test]
fn never_above_the_optimum_from_a_graph_that_lacks_nearly_all_edges() {
    for_each_case(3..=9, |case| {
        with_check(&case.instance, |check| {
            let trip = case.instance.solve(Duration::ZERO, 0, None, &GO);
            let optimum = trip.unwrap().cost;
            for size in [0.0, 5.0, 50.0, 1e14] {
                let cities = case.costs.len();
                let prices = check.random_prices(cities, size, false);
                let chain: Vec<_> = (1..cities).map(|city| [city - 1, city]).collect();
                let graph = SparseGraph::closed_for(case.endpoints, cities);
                let mut graph = check.graph(graph, &chain);
                let bound = check.bound(&mut graph, case.endpoints, &prices);
                assert!(bound <= optimum, "{}: {bound} > {optimum}", case.name);
            }
        });
    });
}

/// Anywhere in a square, or in clusters if `clusters` is not 0.
fn random_places(cities: usize, clusters: usize) -> Vec<[f64; 2]> {
    let mut random = Random(cities as u64);
    let mut anywhere = || [random.up_to(1e6), random.up_to(1e6)];
    let middles: Vec<_> = (0..clusters).map(|_| anywhere()).collect();
    (0..cities)
        .map(|city| match middles.get(city % clusters.max(1)) {
            Some([x, y]) => {
                let [right, up] = anywhere();
                [x + 0.02 * right, y + 0.02 * up]
            }
            None => anywhere(),
        })
        .collect()
}

fn bound_of(xy: Vec<[f64; 2]>, metric: Metric, endpoints: EndpointMode) -> f64 {
    let instance = Instance::from_coordinates(xy, metric, endpoints).unwrap();
    instance.lower_bound(&GO).unwrap()
}

#[test]
fn many_cities_in_few_places() {
    for metric in METRICS {
        for endpoints in [EndpointMode::RoundTrip, EndpointMode::FreeEnds] {
            assert_eq!(bound_of(vec![[3.5, -1.0]; 300], metric, endpoints), 0.0);
        }
        let xy =
            (0..400).map(|city| [[0.0, 0.0], [0.0, 30.0], [40.0, 30.0], [40.0, 0.0]][city % 4]);
        let xy: Vec<_> = xy.collect();
        let around = bound_of(xy.clone(), metric, EndpointMode::RoundTrip);
        assert!((99.9..=140.0).contains(&around), "{metric:?}: {around}");
        let one_way = bound_of(xy, metric, EndpointMode::FreeEnds);
        assert!((99.9..=100.0).contains(&one_way), "{metric:?}: {one_way}");
    }
}

/// A tree only goes along the line, but a tour also has to come back.
#[test]
fn cities_on_a_line() {
    let line = |slope: f64| (0..500).map(move |x| [f64::from(x), slope * f64::from(x)]);
    for slope in [0.0, 1.0] {
        let length = 499.0 * f64::hypot(1.0, slope);
        let there = bound_of(
            line(slope).collect(),
            Metric::Euclidean,
            EndpointMode::FreeEnds,
        );
        assert!(there <= length && there >= 0.999 * length, "{there}");
        let and_back = bound_of(
            line(slope).collect(),
            Metric::Euclidean,
            EndpointMode::RoundTrip,
        );
        assert!(and_back <= 2.0 * length && and_back >= length, "{and_back}");
    }
}

#[test]
fn is_the_same_on_every_run() {
    let xy = random_places(300, 5);
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStart { start: 7 },
    ] {
        let bound = || bound_of(xy.clone(), Metric::Euclidean, endpoints);
        assert_eq!(bound().to_bits(), bound().to_bits());
    }
}

/// Optimal tours are typically 0.5 to 0.9% above the bound, and these are a bit longer. On clustered
/// cities, the bound only gets this close with extra steps for whole clusters.
#[test]
fn is_close_to_good_tours() {
    for clusters in [0, 20] {
        let xy = random_places(1_000, clusters);
        for endpoints in [EndpointMode::RoundTrip, EndpointMode::FreeEnds] {
            let instance = Instance::from_coordinates(xy.clone(), Metric::Rounded, endpoints);
            let instance = instance.unwrap();
            let bound = instance.lower_bound(&GO).unwrap();
            let trip = instance
                .search(Limit::Kicks(1_000), 1, Some(1), &GO)
                .unwrap();
            let gap = 100.0 * (trip.cost / bound - 1.0);
            let name = format!("{clusters} clusters, {endpoints:?}");
            assert!((0.0..2.0).contains(&gap), "{name}: {gap}%");
        }
    }
}

#[test]
fn stops_when_told_to() {
    let xy = random_places(20_000, 0);
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
    let instance = instance.unwrap();
    assert_eq!(
        instance.lower_bound(&AtomicBool::new(true)),
        Err(Error::Stopped)
    );
    // Even a release build would otherwise take several times as long.
    for after in [1, 30, 200].map(Duration::from_millis) {
        let stop = AtomicBool::new(false);
        thread::scope(|scope| {
            let call = scope.spawn(|| instance.lower_bound(&stop));
            thread::sleep(after);
            stop.store(true, Ordering::Relaxed);
            assert_eq!(call.join().unwrap(), Err(Error::Stopped));
        });
    }
}
