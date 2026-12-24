use std::ops::RangeInclusive;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, for_each_case};
use crate::city_prices::{
    Closest, PriceRounds, SparseGraph, best_prices, center, city_prices, rounds_left,
};
use crate::costs::{Coordinates, Costs, Matrix, Unrounded, with_costs};
use crate::path::{Path, with_round_trip};
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error};

static GO: AtomicBool = AtomicBool::new(false);

fn for_each_symmetric_case(cities: RangeInclusive<usize>, test: impl Fn(&Case)) {
    for_each_case(cities, |case| {
        if case.symmetric() {
            test(case);
        }
    });
}

/// All pairs of cities, although the graph is meant for fewer.
fn complete_graph(case: &Case) -> SparseGraph {
    fn add_all<C: Costs>(costs: &C) -> SparseGraph {
        let mut graph = SparseGraph::of(costs);
        for a in 0..costs.cities() {
            for b in (0..a).filter(|&b| !costs.is_locked(a, b)) {
                graph.add(costs, a, b);
            }
        }
        graph
    }
    with_costs!(&case.instance.costs, costs => {
        with_round_trip!(costs, case.endpoints, tour, _open => add_all(tour))
    })
}

/// The costs of the round trip behind each endpoint mode, and the locked edge. Trees leave out what
/// the locked edge costs, so here it is free.
fn tour_costs(case: &Case) -> (Vec<Vec<f64>>, Option<[usize; 2]>) {
    let (mut costs, real) = (case.costs.clone(), case.costs.len());
    if let EndpointMode::FixedStartAndEnd { start, end } = case.endpoints {
        (costs[start][end], costs[end][start]) = (0.0, 0.0);
        return (costs, Some([start, end]));
    }
    if case.endpoints != EndpointMode::RoundTrip {
        costs.iter_mut().for_each(|row| row.push(0.0));
        costs.push(vec![0.0; real + 1]);
    }
    match case.endpoints {
        EndpointMode::FixedStart { start } => (costs, Some([start, real])),
        _ => (costs, None),
    }
}

fn random_prices(cities: usize) -> Vec<f64> {
    let mut random = Random(7);
    (0..cities).map(|_| random.up_to(100.0) - 50.0).collect()
}

/// The cost of the cheapest spanning tree with prices that contains the edges in `forced`. It grows
/// from city 0 by the cheapest edge to a new city.
fn tree_cost(costs: &[Vec<f64>], prices: &[f64], forced: &[[usize; 2]]) -> f64 {
    let priced = |[a, b]: [usize; 2]| costs[a][b] + prices[a] + prices[b];
    let key = |[a, b]: [usize; 2]| {
        if forced.contains(&[a, b]) || forced.contains(&[b, a]) {
            f64::NEG_INFINITY
        } else {
            priced([a, b])
        }
    };
    let mut inside = vec![0];
    let mut cost = 0.0;
    while inside.len() < prices.len() {
        let new = (0..prices.len()).filter(|city| !inside.contains(city));
        let next = new
            .flat_map(|b| inside.iter().map(move |&a| [a, b]))
            .min_by(|&a, &b| key(a).total_cmp(&key(b)))
            .unwrap();
        cost += priced(next);
        inside.push(next[1]);
    }
    cost
}

#[test]
fn the_tree_is_the_cheapest_with_prices() {
    for_each_symmetric_case(3..=12, |case| {
        let (costs, locked) = tour_costs(case);
        let cities = costs.len();
        for prices in [vec![0.0; cities], random_prices(cities)] {
            let tree = complete_graph(case).cheapest_tree(&prices);
            // The value leaves out what the prices add to every tour.
            let expected =
                tree_cost(&costs, &prices, locked.as_slice()) - 2.0 * prices.iter().sum::<f64>();
            let rounding = 1e-11 * (100.0 * cities as f64 + expected.abs());
            assert!((tree.value - expected).abs() <= rounding, "{}", case.name);
            let ends: u32 = tree.degrees.iter().sum();
            assert_eq!(ends as usize, 2 * (cities - 1), "{}", case.name);
        }
    });
}

/// One more edge at each end of a path, or at the ends of one edge of a round trip.
#[test]
fn closed_trees_have_what_every_trip_has() {
    for_each_symmetric_case(3..=9, |case| {
        let cities = case.costs.len();
        let prices = random_prices(cities);
        let tree_on = |mut graph: SparseGraph| {
            for (a, b) in (0..cities).flat_map(|a| (0..a).map(move |b| (a, b))) {
                with_costs!(&case.instance.costs, costs => graph.add(costs, a, b));
            }
            graph.cheapest_tree(&prices)
        };
        let tree = tree_on(SparseGraph::closed_for(case.endpoints, cities));
        let second_cheapest = |city: usize| {
            let others = (0..cities).filter(|&other| other != city);
            let priced = others.map(|b| case.costs[city][b] + prices[city] + prices[b]);
            let mut priced: Vec<_> = priced.collect();
            priced.sort_by(f64::total_cmp);
            priced[1]
        };
        let pairs = (0..cities).flat_map(|a| (0..cities).map(move |b| (a, b)));
        let ends = pairs.filter(|&(a, b)| match case.endpoints {
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => a != b,
            EndpointMode::FixedStart { start } => a == start && b != start,
            EndpointMode::FixedStartAndEnd { start, end } => a == start && b == end,
        });
        let closing = match case.endpoints {
            EndpointMode::RoundTrip => (0..cities).map(second_cheapest).fold(-1e9, f64::max),
            _ => ends.map(|(a, b)| prices[a] + prices[b]).fold(1e9, f64::min),
        };
        let cost = tree_cost(&case.costs, &prices, &[]);
        let expected = cost + closing - 2.0 * prices.iter().sum::<f64>();
        let rounding = 1e-11 * (100.0 * cities as f64 + cost.abs() + closing.abs());
        assert!((tree.value - expected).abs() <= rounding, "{}", case.name);
        let mut degrees = tree_on(SparseGraph::new(cities)).degrees;
        let [a, b] = tree.closing.unwrap();
        degrees[a as usize] += 1;
        degrees[b as usize] += 1;
        assert_eq!(tree.degrees, degrees, "{}", case.name);
    });
}

#[test]
fn the_closest_edges_raise_the_cost_of_the_tree_least() {
    for_each_symmetric_case(3..=9, |case| {
        let (costs, locked) = tour_costs(case);
        let cities = costs.len();
        let is_locked = |a, b| locked.is_some_and(|edge| edge == [a, b] || edge == [b, a]);
        let prices = random_prices(cities);
        let cheapest = tree_cost(&costs, &prices, locked.as_slice());
        let closest = complete_graph(case).closest_to_tree(&prices);
        let largest = costs.iter().flatten().fold(100.0, |a: f64, &b| a.max(b));
        for city in 0..cities {
            let extra = |other| {
                let forced: Vec<_> = locked.into_iter().chain([[city, other]]).collect();
                tree_cost(&costs, &prices, &forced) - cheapest
            };
            // The dummy city is left out, but has a longer list of its own.
            let others = (0..case.costs.len()).filter(|&b| b != city && !is_locked(city, b));
            let mut expected: Vec<_> = others.map(extra).collect();
            expected.sort_by(f64::total_cmp);
            expected.truncate(if city < case.costs.len() { 5 } else { 8 });
            let found: Vec<_> = closest.of(city).collect();
            assert!(!found.contains(&case.costs.len()), "{}", case.name);
            assert!(!found.iter().any(|&other| is_locked(city, other)));
            let found: Vec<_> = found.into_iter().map(extra).collect();
            assert_eq!(found.len(), expected.len(), "{}", case.name);
            for (found, expected) in found.into_iter().zip(expected) {
                assert!((found - expected).abs() <= 1e-11 * largest, "{}", case.name);
            }
        }
    });
}

/// Its edges are free, so without a price it would be joined to every other city.
#[test]
fn the_dummy_city_starts_with_the_longest_edge_as_its_price_and_rises_slowly() {
    let xy = vec![[0.0, 0.0], [1.0, 0.0], [3.0, 0.0], [6.0, 0.0], [10.0, 0.0]];
    let costs = Coordinates::<Unrounded>::new(xy, 10.0);
    let test = |mut graph: SparseGraph| {
        for a in 0..5 {
            for b in 0..a {
                graph.add(&costs, a, b);
            }
        }
        let mut rounds = PriceRounds::new(&mut graph);
        assert_eq!(rounds.best, [0.0, 0.0, 0.0, 0.0, 0.0, 4.0]);
        assert_eq!(rounds.mean_edge, 10.0 / 6.0);
        // As if it had 100 edges in the tree.
        rounds.tree.degrees[5] = 100;
        rounds.next(&mut graph, 1.0);
        rounds.prices[5]
    };
    for graph in [
        SparseGraph::of(&Path::anywhere(&costs)),
        SparseGraph::of(&Path::from(&costs, 2)),
    ] {
        assert_eq!(test(graph), 4.0 + 0.7 * 3.0);
    }
}

/// The best prices leave few cities with other than two edges, and the dummy city is no exception.
#[test]
fn prices_make_the_dummy_city_much_like_the_others() {
    let xy = random_places(1_000);
    let costs = Coordinates::<Unrounded>::new(xy.clone(), 150.0);
    let path = Path::anywhere(&costs);
    let watch = &mut Watch::new(Limit::Kicks(0), &GO);
    let mut graph = SparseGraph::around_each_city(&path, &xy, watch)
        .unwrap()
        .unwrap();
    let without = PriceRounds::new(&mut graph).tree.value;
    let prices = best_prices(&mut graph, Duration::ZERO, watch).unwrap();
    let tree = graph.cheapest_tree(&prices);
    assert!(
        tree.value > 1.08 * without,
        "from {without} to {}",
        tree.value
    );
    assert!(
        (1..=4).contains(&tree.degrees[1_000]),
        "{}",
        tree.degrees[1_000]
    );
}

/// Raising all prices for leaving and lowering those for entering by as much changes no tour, but
/// would let both grow without end.
#[test]
fn prices_for_leaving_and_entering_stay_centered() {
    const CITIES: usize = 30;
    let mut random = Random(3);
    let costs = Matrix::<false> {
        costs: (0..CITIES * CITIES).map(|_| random.up_to(100.0)).collect(),
        cities: CITIES,
        largest: 100.0,
    };
    let graph = SparseGraph::closed_for(EndpointMode::RoundTrip, CITIES);
    let mut graph = graph.with_directions();
    for (a, b) in (0..CITIES).flat_map(|a| (0..CITIES).map(move |b| (a, b))) {
        if a != b {
            graph.add(&costs, a, b);
        }
    }
    let shifted: Vec<_> = (0..2 * CITIES)
        .map(|end| random.up_to(10.0) + if end < CITIES { 1e3 } else { -2e3 })
        .collect();
    let apart = |prices: &[f64]| {
        let (leaving, entering) = prices.split_at(CITIES);
        (leaving.iter().sum::<f64>() - entering.iter().sum::<f64>()).abs()
    };

    let mut centered = shifted.clone();
    center(&mut centered);
    assert!(apart(&centered) < 1e-9);
    let [before, after] = [&shifted, &centered].map(|prices| graph.cheapest_tree(prices).value);
    assert!((before - after).abs() < 1e-9, "{before}, {after}");

    let mut rounds = PriceRounds::starting_from(&mut graph, shifted);
    for _ in 0..20 {
        rounds.next(&mut graph, 5.0);
        assert!(apart(&rounds.prices) < 1e-9);
    }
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
            let mut left = rounds_left(100, time(0), ms(budget));
            while left > 0 {
                spent += time(done);
                done += 1;
                let average = spent / done as u32;
                left = rounds_left(100 - done, average, ms(budget).saturating_sub(spent));
            }
            assert!(done <= 100);
            assert!(
                spent <= ms(budget),
                "{done} rounds in {spent:?} of {budget}"
            );
        }
    }
    assert_eq!(rounds_left(100, ms(1), Duration::MAX), 100);
    assert_eq!(rounds_left(100, Duration::ZERO, Duration::ZERO), 0);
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
        if case.endpoints != EndpointMode::RoundTrip {
            return;
        }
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
