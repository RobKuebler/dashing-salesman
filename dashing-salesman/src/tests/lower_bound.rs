use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::assignment::cheapest_by_brute_force;
use super::cases::{Random, for_each_case};
use crate::city_prices::{SparseGraph, Tree};
use crate::costs::{AnyCosts, Coordinates, Costs, Matrix, Rounding};
use crate::kd_tree::KdTree;
use crate::lower_bound::{Check, NearCheck};
use crate::matrix_lower_bound::{RowCheck, equalizing_prices};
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

/// A matrix with a cost for each pair of different cities.
fn matrix(cities: usize, mut cost: impl FnMut(usize, usize) -> f64) -> Vec<f64> {
    let pairs = (0..cities).flat_map(|from| (0..cities).map(move |to| (from, to)));
    let cost = pairs.map(|(from, to)| if from == to { f64::NAN } else { cost(from, to) });
    cost.collect()
}

fn distances(xy: &[[f64; 2]]) -> Vec<f64> {
    matrix(xy.len(), |a, b| {
        f64::hypot(xy[a][0] - xy[b][0], xy[a][1] - xy[b][1])
    })
}

#[test]
fn never_above_the_optimum_with_extreme_matrices() {
    for cities in 1..=9 {
        let mut random = Random(cities as u64);
        let xy = random_places(cities, 0);
        let distance = |a: usize, b: usize| f64::hypot(xy[a][0] - xy[b][0], xy[a][1] - xy[b][1]);
        let service: Vec<_> = (0..cities).map(|_| random.up_to(1e7)).collect();
        let largest = 0.999 * f64::MAX / cities as f64;
        let mut check = |kind: &str, cost: &dyn Fn(&mut Random, usize, usize) -> f64| {
            let costs = matrix(cities, |from, to| cost(&mut random, from, to));
            let mirrored = matrix(cities, |a, b| costs[a.min(b) * cities + a.max(b)]);
            for costs in [costs, mirrored] {
                let mut all_ends = vec![EndpointMode::RoundTrip, EndpointMode::FreeEnds];
                if cities > 1 {
                    all_ends.push(EndpointMode::FixedStartAndEnd { start: 1, end: 0 });
                    all_ends.push(EndpointMode::FixedStart { start: 1 });
                }
                for endpoints in all_ends {
                    let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
                    checked_bound(&instance, &format!("{kind}, {endpoints:?}, {costs:?}"));
                }
            }
        };
        check("all equal", &|_, _, _| 0.1);
        check("all zero", &|_, _, _| 0.0);
        check("all as large as allowed", &|_, _, _| largest);
        check("up to the largest", &|random, _, _| random.up_to(largest));
        check("tiny", &|random, _, _| random.up_to(1e-310));
        check("of very different sizes", &|random, _, _| {
            10f64.powf(random.up_to(40.0) - 20.0)
        });
        check("whole beyond 2^53", &|random, _, _| {
            random.up_to(1e18).round()
        });
        check("whole, close to 2^53", &|random, _, _| {
            random.up_to(2e15).round()
        });
        check("mostly missing", &|random, _, _| {
            if random.whole(3) > 0.0 {
                1e9
            } else {
                random.up_to(1.0)
            }
        });
        check("missing at 1e15", &|random, _, _| {
            if random.whole(3) > 0.0 {
                1e15
            } else {
                random.up_to(1.0)
            }
        });
        check(
            "nothing into city 0, nothing out of city 1",
            &|random, from, to| {
                if to == 0 || from == 1 {
                    1e9
                } else {
                    random.up_to(100.0)
                }
            },
        );
        check("symmetric with service times", &|_, from, to| {
            distance(from, to) + service[from]
        });
        check("almost symmetric", &|random, from, to| {
            distance(from, to) * (1.0 + random.up_to(1e-11))
        });
        check("nearly symmetric", &|random, from, to| {
            distance(from, to) + random.up_to(1.0)
        });
    }
}

/// Sums of such costs and prices can be too large for a number.
#[test]
fn copes_with_the_largest_costs() {
    const CITIES: usize = 25;
    for seed in 0..10 {
        let mut random = Random(seed);
        let costs = matrix(CITIES, |_, _| {
            if random.up_to(1.0) < 0.15 {
                0.0
            } else {
                0.999 * f64::MAX / CITIES as f64
            }
        });
        let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
        assert!(instance.lower_bound(&GO).unwrap().is_finite());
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
    fn cheap_edges(
        &self,
        tree: &Tree,
        prices: &[f64],
        limit: &dyn Fn(f64) -> f64,
        most: usize,
    ) -> Option<Vec<[usize; 2]>>;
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

    fn cheap_edges(
        &self,
        tree: &Tree,
        prices: &[f64],
        limit: &dyn Fn(f64) -> f64,
        most: usize,
    ) -> Option<Vec<[usize; 2]>> {
        let found = self.cheap_edges(tree, prices, limit, most).unwrap()?;
        let found = found.iter();
        Some(found.map(|pair| pair.map(|city| city as usize)).collect())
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

/// The dearest edge between any two cities in the cheapest tree, found by joining whole groups.
fn dearest_between(check: &dyn AnyCheck, cities: usize, prices: &[f64]) -> Vec<Vec<f64>> {
    let mut edges: Vec<_> = check.pairs(cities).collect();
    edges.sort_by(|&a, &b| check.priced(prices, a).total_cmp(&check.priced(prices, b)));
    let mut group: Vec<_> = (0..cities).collect();
    let mut dearest = vec![vec![f64::NAN; cities]; cities];
    for [a, b] in edges {
        let (one, other) = (group[a], group[b]);
        if one == other {
            continue;
        }
        for (x, y) in (0..cities).flat_map(|x| (0..cities).map(move |y| (x, y))) {
            if [group[x], group[y]] == [one, other] {
                dearest[x][y] = check.priced(prices, [a, b]);
                dearest[y][x] = dearest[x][y];
            }
        }
        let others = group.iter_mut().filter(|group| **group == other);
        others.for_each(|group| *group = one);
    }
    dearest
}

/// The exact solve relies on that: an edge that is not named never comes back.
#[test]
fn finds_every_edge_up_to_a_limit_exactly_once() {
    let seen = [Cell::new(0), Cell::new(0)];
    let test = |instance: &Instance, name: &str| {
        with_check(instance, |check| {
            let cities = instance.cities();
            for size in [0.0, 100.0] {
                let prices = check.random_prices(cities, size, true);
                let pairs: Vec<_> = check.pairs(cities).collect();
                let mut graph = check.graph(SparseGraph::new(cities), &pairs);
                let tree = graph.cheapest_tree(&prices);
                let dearest = dearest_between(check, cities, &prices);
                for slack in [0.0, 1.0, 40.0, f64::INFINITY] {
                    let limit = |dearest: f64| dearest + slack;
                    let sorted = |[a, b]: [usize; 2]| match check.symmetric() {
                        true => [a.max(b), a.min(b)],
                        false => [a, b],
                    };
                    let cheap = |&[a, b]: &[usize; 2]| {
                        check.priced(&prices, [a, b]) <= limit(dearest[a][b])
                    };
                    let expected: Vec<_> = pairs.iter().copied().filter(cheap).collect();
                    let find = |most| check.cheap_edges(&tree, &prices, &limit, most);
                    let found = find(expected.len()).expect(name);
                    let mut found: Vec<_> = found.into_iter().map(sorted).collect();
                    found.sort_unstable();
                    assert_eq!(found, expected, "{name}, prices {size}, slack {slack}");
                    assert_eq!(find(expected.len() - 1), None, "{name}");
                    let all = expected.len() == pairs.len();
                    let seen = &seen[usize::from(all)];
                    seen.set(seen.get() + 1);
                }
            }
        });
    };
    for_each_case(16..=16, |case| test(&case.instance, &case.name));
    for metric in METRICS {
        let xy = random_places(100, 5);
        let instance = Instance::from_coordinates(xy, metric, EndpointMode::RoundTrip);
        test(&instance.unwrap(), &format!("100 cities, {metric:?}"));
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
pub fn random_places(cities: usize, clusters: usize) -> Vec<[f64; 2]> {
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
/// cities, the bound only gets this close with extra steps for whole clusters. With few clusters, the
/// price rounds also have to start again, because the graph lacks edges between them.
#[test]
fn is_close_to_good_tours() {
    for (cities, clusters) in [(1_000, 0), (1_000, 20), (400, 10), (401, 5), (201, 3)] {
        let xy = random_places(cities, clusters);
        for endpoints in [EndpointMode::RoundTrip, EndpointMode::FreeEnds] {
            let instance = Instance::from_coordinates(xy.clone(), Metric::Rounded, endpoints);
            let instance = instance.unwrap();
            let bound = instance.lower_bound(&GO).unwrap();
            let trip = instance
                .search(Limit::Kicks(1_000), 1, Some(1), &GO)
                .unwrap();
            let gap = 100.0 * (trip.cost / bound - 1.0);
            let name = format!("{cities} cities, {clusters} clusters, {endpoints:?}");
            assert!((0.0..2.0).contains(&gap), "{name}: {gap}%");
        }
    }
}

/// In clusters, all of the cheapest edges stay within one. What every tour pays at a city must not
/// matter either, no matter how much more it is than the rest.
#[test]
fn bounds_of_matrices_are_close_to_good_tours() {
    for (cities, clusters) in [(300, 0), (400, 10)] {
        let xy = random_places(cities, clusters);
        let costs = distances(&xy);
        let mut random = Random(1);
        let service: Vec<_> = (0..cities).map(|_| random.up_to(1e6)).collect();
        let with_service = matrix(cities, |a, b| costs[a * cities + b] + service[a]);
        let path = EndpointMode::FixedStart { start: 7 };
        for (costs, paid, endpoints) in [
            (&costs, 0.0, path),
            (&costs, 0.0, EndpointMode::RoundTrip),
            (&with_service, service.iter().sum(), EndpointMode::RoundTrip),
        ] {
            let instance = Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints);
            let instance = instance.unwrap();
            let trip = instance
                .search(Limit::Kicks(1_000), 1, Some(1), &GO)
                .unwrap();
            let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
            let bound = instance.lower_bound(&GO).unwrap() - paid;
            let gap = 100.0 * (trip.cost / bound - 1.0);
            let name = format!("{cities}, {clusters}, {endpoints:?}, service {paid}");
            assert!((0.0..3.0).contains(&gap), "{name}: {gap}%");
        }
    }
}

/// With few clusters far apart, hundreds of edges between them can meet at one city in some rounds. Its
/// price must not jump too high to come back.
#[test]
fn bounds_of_matrices_with_few_clusters_are_close_to_good_tours() {
    for (cities, clusters) in [(201, 3), (600, 2)] {
        let xy = random_places(cities, clusters);
        let costs = distances(&xy);
        let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
        let trip = instance
            .unwrap()
            .search(Limit::Kicks(300), 1, Some(1), &GO)
            .unwrap();
        let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
        let gap = 100.0 * (trip.cost / instance.lower_bound(&GO).unwrap() - 1.0);
        assert!((0.0..3.0).contains(&gap), "{cities}, {clusters}: {gap}%");
    }
}

/// Such a city has an edge to nearly all others in the first trees, and its price has to rise a lot.
#[test]
fn bounds_of_matrices_with_one_cheap_city_are_close_to_the_optimum() {
    let cities = 300;
    let costs = matrix(cities, |a, b| if a.min(b) == 0 { 1.0 } else { 1_000.0 });
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    // Every tour has 2 edges at city 0.
    let optimum = 2.0 + 298.0 * 1_000.0;
    let gap = 100.0 * (optimum / instance.lower_bound(&GO).unwrap() - 1.0);
    assert!((0.0..0.1).contains(&gap), "{gap}%");
}

/// Three such cities need their prices to rise for longer than one tree. The bound is still some way
/// below the optimum here, so the limit is only about 2% below the bound when this was written. If the
/// edges that count could not double, the bound would be 4% lower.
#[test]
fn prices_rise_ever_faster_at_cheap_cities() {
    let costs = matrix(300, |a, b| match a.min(b) < 3 {
        true => 1.0 + (a.max(b) % 7) as f64,
        false => 1_000.0 + ((a * b) % 50) as f64,
    });
    let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
    let bound = instance.lower_bound(&GO).unwrap();
    assert!((278_600.0..300_000.0).contains(&bound), "{bound}");
}

/// Adding a city that costs nothing to reach is a common way to ask for a path. The bound is weaker
/// than that of a path, but must not fall far behind it.
#[test]
fn bound_of_a_matrix_with_a_dummy_city_is_not_far_below_a_good_path() {
    let cities = 300;
    let xy = random_places(cities, 0);
    let costs = distances(&xy);
    let with_dummy = matrix(cities + 1, |a, b| match a.max(b) == cities {
        true => 0.0,
        false => costs[a * cities + b],
    });
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::FreeEnds);
    let path = instance
        .unwrap()
        .search(Limit::Kicks(300), 1, Some(1), &GO)
        .unwrap();
    let instance = Instance::from_matrix(with_dummy, EndpointMode::RoundTrip).unwrap();
    let gap = 100.0 * (path.cost / instance.lower_bound(&GO).unwrap() - 1.0);
    assert!((0.0..10.0).contains(&gap), "{gap}%");
}

/// The cost of a cheapest spanning tree, which any trip contains, by Prim's method.
fn cheapest_tree_directly(costs: &[Vec<f64>]) -> f64 {
    let mut left: Vec<_> = (1..costs.len()).map(|city| (f64::INFINITY, city)).collect();
    let (mut last, mut total) = (0, 0.0);
    while !left.is_empty() {
        for (cheapest, city) in &mut left {
            *cheapest = cheapest.min(costs[last][*city]).min(costs[*city][last]);
        }
        let next = (0..left.len()).min_by(|&a, &b| left[a].0.total_cmp(&left[b].0));
        let (cost, city) = left.swap_remove(next.unwrap());
        total += cost;
        last = city;
    }
    total
}

#[test]
fn never_below_the_assignment() {
    for_each_case(3..=7, |case| {
        if case.endpoints != EndpointMode::RoundTrip || case.symmetric() {
            return;
        }
        let bound = case.instance.lower_bound(&GO).unwrap();
        let cities = case.costs.len();
        let costs = matrix(cities, |from, to| case.costs[from][to]);
        let assignment = cheapest_by_brute_force(&costs, cities);
        assert!(
            bound >= (1.0 - 1e-12) * assignment,
            "{}: {bound} < {assignment}",
            case.name
        );
    });
}

/// Prices that turn out bad must not make the bound worse than having none.
#[test]
fn never_below_a_tree_without_prices() {
    let check = |instance: &Instance, costs: &[Vec<f64>], name: &str| {
        let bound = instance.lower_bound(&GO).unwrap();
        let tree = cheapest_tree_directly(costs);
        assert!(bound >= (1.0 - 1e-12) * tree, "{name}: {bound} < {tree}");
    };
    for_each_case(3..=9, |case| {
        check(&case.instance, &case.costs, &case.name);
    });
    // Every city hangs on city 0 alone, so taking out what each city has to pay costs this one most.
    for cities in [10, 50] {
        for symmetric in [true, false] {
            let mut random = Random(cities as u64);
            let costs = matrix(cities, |a, b| {
                let extra = if symmetric { 0.0 } else { random.whole(3) };
                extra + if a == 0 || b == 0 { 100.0 } else { 150.0 }
            });
            let rows: Vec<_> = costs.chunks(cities).map(|row| row.to_vec()).collect();
            for endpoints in [EndpointMode::RoundTrip, EndpointMode::FreeEnds] {
                let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
                let name = format!("hub, {cities} cities, {symmetric}, {endpoints:?}");
                check(&instance, &rows, &name);
            }
        }
    }
}

/// Missing connections must neither get into the bound nor into its margin, if a trip can do without.
#[test]
fn missing_connections_do_not_spoil_the_bound() {
    const CITIES: usize = 300;
    for symmetric in [true, false] {
        for whole in [true, false] {
            let mut random = Random(9);
            let steps: Vec<_> = (0..CITIES).map(|_| random.up_to(100.0)).collect();
            let steps = steps
                .iter()
                .map(|cost| if whole { cost.ceil() } else { *cost });
            let steps: Vec<_> = steps.collect();
            // Only the way around is left.
            let costs = matrix(CITIES, |from, to| {
                if to == (from + 1) % CITIES {
                    steps[from]
                } else if symmetric && from == (to + 1) % CITIES {
                    steps[to]
                } else {
                    1e9
                }
            });
            for (endpoints, count) in [
                (EndpointMode::RoundTrip, CITIES),
                (EndpointMode::FixedStart { start: 0 }, CITIES - 1),
            ] {
                let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
                let bound = instance.lower_bound(&GO).unwrap();
                let optimum = steps[..count].iter().sum::<f64>();
                let name = format!("{symmetric}, {whole}, {endpoints:?}: {bound} of {optimum}");
                assert!(
                    bound <= optimum && bound >= 0.999_999_999 * optimum,
                    "{name}"
                );
                assert!(!whole || bound == optimum, "{name}");
            }
        }
    }
}

/// On such costs, the assignment alone is far too low, and so is a tree without prices.
#[test]
fn asymmetric_bounds_are_close_to_the_optimum() {
    let mut gaps = Vec::new();
    for seed in 0..20 {
        let mut random = Random(seed);
        let xy = random_places(12, 0);
        let costs = matrix(12, |a, b| {
            let distance = f64::hypot(xy[a][0] - xy[b][0], xy[a][1] - xy[b][1]);
            distance * (1.0 + random.up_to(0.3))
        });
        for endpoints in [
            EndpointMode::RoundTrip,
            EndpointMode::FixedStartAndEnd { start: 1, end: 0 },
            EndpointMode::FixedStart { start: 1 },
            EndpointMode::FreeEnds,
        ] {
            let instance = Instance::from_matrix(costs.clone(), endpoints).unwrap();
            let bound = checked_bound(&instance, "distances with a random surcharge");
            let optimum = instance.solve(Duration::ZERO, 0, None, &GO).unwrap().cost;
            gaps.push(100.0 * (optimum / bound - 1.0));
        }
    }
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    assert!(mean < 2.0, "{mean}%");
}

#[test]
fn finds_prices_that_make_a_matrix_symmetric() {
    let equalizing = |costs: &[f64]| {
        let cities = costs.len().isqrt();
        let costs = Matrix::<false> {
            costs: costs.to_vec(),
            cities,
            largest: 0.0,
        };
        equalizing_prices(&costs, &GO).unwrap()
    };
    for cities in [2, 3, 10, 150] {
        let mut random = Random(cities as u64);
        let shared = matrix(cities, |_, _| random.up_to(1.0));
        let shares: Vec<_> = (0..2 * cities).map(|_| random.up_to(1e3)).collect();
        let mut costs = matrix(cities, |a, b| {
            shared[a.min(b) * cities + a.max(b)] + shares[a] + shares[cities + b]
        });
        let prices = equalizing(&costs).expect("one price per city is enough");
        let priced = matrix(cities, |a, b| {
            costs[a * cities + b] + prices[a] + prices[cities + b]
        });
        for (a, b) in (0..cities).flat_map(|a| (0..a).map(move |b| (a, b))) {
            let difference = priced[a * cities + b] - priced[b * cities + a];
            assert!(difference.abs() < 1e-9, "{cities}: {difference}");
        }
        // Two cities always have such prices.
        costs[1] += 1e-6;
        assert_eq!(equalizing(&costs).is_some(), cities == 2);
    }
    // Missing connections of one city hide nothing about the others.
    for missing in [1e9, 1e15] {
        let mut random = Random(1);
        let costs = matrix(10, |a, b| match a.min(b) {
            0 => missing,
            _ => 1.0 + random.up_to(1e-3),
        });
        assert!(equalizing(&costs).is_none(), "{missing}");
    }
}

#[test]
fn stops_when_told_to() {
    let xy = random_places(20_000, 0);
    stops_early(
        Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip).unwrap(),
    );
    let mut random = Random(1);
    let costs = matrix(1_000, |_, _| random.up_to(1.0));
    let mirrored = matrix(1_000, |a, b| costs[a.min(b) * 1_000 + a.max(b)]);
    for costs in [costs, mirrored] {
        stops_early(Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap());
    }
}

fn stops_early(instance: Instance) {
    assert_eq!(
        instance.lower_bound(&AtomicBool::new(true)),
        Err(Error::Stopped)
    );
    // Even a release build would otherwise take several times as long with coordinates.
    let last = if instance.cities() > 1_000 { 200 } else { 10 };
    for after in [1, 5, last].map(Duration::from_millis) {
        let stop = AtomicBool::new(false);
        thread::scope(|scope| {
            let call = scope.spawn(|| instance.lower_bound(&stop));
            thread::sleep(after);
            stop.store(true, Ordering::Relaxed);
            assert_eq!(call.join().unwrap(), Err(Error::Stopped));
        });
    }
}
