use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, for_each_case};
use crate::city_prices::{Closest, SparseGraph, best_prices, city_prices, rounds_left};
use crate::costs::{Coordinates, Costs, Unrounded, with_costs};
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error};

static GO: AtomicBool = AtomicBool::new(false);

fn for_each_symmetric_case(cities: RangeInclusive<usize>, test: impl Fn(&Case)) {
    for_each_case(cities, |case| {
        if case.symmetric() && case.endpoints == EndpointMode::RoundTrip {
            test(case);
        }
    });
}

/// All pairs of cities, although the graph is meant for fewer.
fn complete_graph(case: &Case) -> SparseGraph {
    fn add_all<C: Costs>(costs: &C) -> SparseGraph {
        let mut graph = SparseGraph::new(costs.cities());
        for a in 0..costs.cities() {
            for b in 0..a {
                graph.add(costs, a, b);
            }
        }
        graph
    }
    with_costs!(&case.instance.costs, costs => add_all(costs))
}

fn random_prices(cities: usize) -> Vec<f64> {
    let mut random = Random(7);
    (0..cities).map(|_| random.up_to(100.0) - 50.0).collect()
}

fn priced(case: &Case, prices: &[f64], a: usize, b: usize) -> f64 {
    case.costs[a][b] + prices[a] + prices[b]
}

/// The cost of the cheapest spanning tree with prices. It grows from city 0, or from the edge that
/// it has to contain, by the cheapest edge to a new city.
fn tree_cost(case: &Case, prices: &[f64], edge: Option<(usize, usize)>) -> f64 {
    let mut inside = vec![0];
    let mut cost = 0.0;
    if let Some((a, b)) = edge {
        inside = vec![a, b];
        cost = priced(case, prices, a, b);
    }
    while inside.len() < prices.len() {
        let new = (0..prices.len()).filter(|city| !inside.contains(city));
        let (next, city) = new
            .flat_map(|b| inside.iter().map(move |&a| (priced(case, prices, a, b), b)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .unwrap();
        cost += next;
        inside.push(city);
    }
    cost
}

#[test]
fn the_tree_is_the_cheapest_with_prices() {
    for_each_symmetric_case(1..=12, |case| {
        let cities = case.costs.len();
        for prices in [vec![0.0; cities], random_prices(cities)] {
            let tree = complete_graph(case).cheapest_tree(&prices);
            // The value leaves out what the prices add to every tour.
            let expected = tree_cost(case, &prices, None) - 2.0 * prices.iter().sum::<f64>();
            let rounding = 1e-11 * (100.0 * cities as f64 + expected.abs());
            assert!((tree.value - expected).abs() <= rounding, "{}", case.name);
            let ends: u32 = tree.degrees.iter().sum();
            assert_eq!(ends as usize, 2 * (cities - 1), "{}", case.name);
        }
    });
}

#[test]
fn the_closest_edges_raise_the_cost_of_the_tree_least() {
    for_each_symmetric_case(1..=9, |case| {
        let cities = case.costs.len();
        let prices = random_prices(cities);
        let cheapest = tree_cost(case, &prices, None);
        let closest = complete_graph(case).closest_to_tree(&prices);
        for city in 0..cities {
            let extra = |other| tree_cost(case, &prices, Some((city, other))) - cheapest;
            let mut expected: Vec<_> = (0..cities).filter(|&b| b != city).map(extra).collect();
            expected.sort_by(f64::total_cmp);
            expected.truncate(5);
            let found: Vec<_> = closest.of(city).map(extra).collect();
            assert_eq!(found.len(), expected.len(), "{}", case.name);
            for (found, expected) in found.into_iter().zip(expected) {
                let largest = case
                    .costs
                    .iter()
                    .flatten()
                    .fold(100.0, |a: f64, &b| a.max(b));
                assert!((found - expected).abs() <= 1e-11 * largest, "{}", case.name);
            }
        }
    });
}

fn find(xy: &[[f64; 2]], limit: Limit) -> (Vec<f64>, Closest) {
    let costs = Coordinates::<Unrounded>::new(xy.to_vec(), 1e3);
    let found = city_prices(&costs, xy, &mut Watch::new(limit, &GO));
    found.unwrap().unwrap()
}

fn random_places(cities: usize) -> Vec<[f64; 2]> {
    let mut random = Random(3);
    (0..cities)
        .map(|_| [random.up_to(100.0), random.up_to(100.0)])
        .collect()
}

/// The trees of many uniform cities cost about 0.65 * sqrt(cities * area), and the best prices are
/// known to raise that to about 0.71.
#[test]
fn prices_raise_the_value_of_the_tree() {
    let xy = random_places(1_000);
    let costs = Coordinates::<Unrounded>::new(xy.clone(), 150.0);
    let mut graph = SparseGraph::new(xy.len());
    for a in 0..xy.len() {
        for b in 0..a {
            graph.add(&costs, a, b);
        }
    }
    let (prices, _) = find(&xy, Limit::Kicks(0));
    let without = graph.cheapest_tree(&vec![0.0; xy.len()]).value;
    let with = graph.cheapest_tree(&prices).value;
    assert!(with > 1.08 * without, "from {without} to {with}");
}

#[test]
fn a_fixed_number_of_rounds_gives_the_same_prices_as_plenty_of_time() {
    let xy = random_places(200);
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    let prices = find(&xy, Limit::Kicks(0)).0;
    assert_eq!(prices, find(&xy, Limit::Kicks(5)).0);
    assert_eq!(prices, find(&xy, Limit::Time { began, budget }).0);
}

/// Rounds that get slower and slower, or one that takes long by chance.
#[test]
fn the_rounds_fit_into_their_time() {
    let ms = Duration::from_millis;
    for slower in [0, 1, 3] {
        for budget in [0, 1, 50, 300, 1_000, 5_000] {
            let time = |round: usize| ms(10 + slower * round as u64 + 40 * (round == 7) as u64);
            let (mut spent, mut done) = (Duration::ZERO, 0);
            let mut left = rounds_left(0, time(0), ms(budget));
            while left > 0 {
                spent += time(done);
                done += 1;
                let average = spent / done as u32;
                left = rounds_left(done, average, ms(budget).saturating_sub(spent));
            }
            assert!(done <= 100);
            assert!(
                spent <= ms(budget),
                "{done} rounds in {spent:?} of {budget}"
            );
        }
    }
    assert_eq!(rounds_left(0, ms(1), Duration::MAX), 100);
    assert_eq!(rounds_left(0, Duration::ZERO, Duration::ZERO), 0);
}

#[test]
fn cities_in_one_place_need_no_prices() {
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    for limit in [Limit::Kicks(0), Limit::Time { began, budget }] {
        let (prices, closest) = find(&[[1.0, 2.0]; 1_000], limit);
        assert_eq!(prices, [0.0; 1_000]);
        assert!((0..1_000).all(|city| closest.of(city).all(|other| other != city)));
    }
}

#[test]
fn no_city_is_twice_among_the_closest() {
    let test = |case: &Case| {
        let Some(xy) = with_costs!(&case.instance.costs, costs => costs.coordinates()) else {
            return;
        };
        let (prices, closest) = find(xy, Limit::Kicks(0));
        let name = &case.name;
        assert!(prices.iter().all(|price| price.is_finite()), "{name}");
        for city in 0..xy.len() {
            let mut found: Vec<_> = closest.of(city).chain([city]).collect();
            assert!(found.len() > 1, "{name}");
            found.sort_unstable();
            assert!(found.is_sorted_by(|a, b| a < b), "{name}: {found:?}");
        }
    };
    for_each_symmetric_case(4..=9, test);
    for_each_symmetric_case(40..=40, test);
}

#[test]
fn stops_when_told_to() {
    let xy = random_places(20);
    let costs = Coordinates::<Unrounded>::new(xy.clone(), 150.0);
    let stop = AtomicBool::new(true);
    let result = city_prices(&costs, &xy, &mut Watch::new(Limit::Kicks(0), &stop));
    assert_eq!(result.err(), Some(Error::Stopped));
}

#[test]
fn stops_during_the_price_rounds() {
    let xy = random_places(5_000);
    let costs = Coordinates::<Unrounded>::new(xy.clone(), 150.0);
    let limit = Limit::Kicks(0);
    let graph = SparseGraph::around_each_city(&costs, &xy, &mut Watch::new(limit, &GO));
    let mut graph = graph.unwrap().unwrap();
    let stop = AtomicBool::new(false);
    let mut watch = Watch::new(limit, &stop);
    let result = thread::scope(|scope| {
        let rounds = scope.spawn(|| best_prices(&mut graph, Duration::ZERO, &mut watch));
        // All rounds together take a few seconds in a debug build.
        thread::sleep(Duration::from_millis(50));
        stop.store(true, Ordering::Relaxed);
        rounds.join().unwrap()
    });
    assert_eq!(result, Err(Error::Stopped));
}
