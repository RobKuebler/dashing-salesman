//! Calls the search directly, because `solve` uses dynamic programming for so few cities.

use std::cell::Cell;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::asymmetric;
use super::cases::{Case, for_each_case};
use super::lower_bound::random_places;
use super::memory::most_held;
use crate::asymmetric::{
    AveragedArcs, Ends, Guide, GuidingPrices, PricedArcs, add_prices, prices_for_path, working_copy,
};
use crate::candidates::Candidates;
use crate::costs::{AnyCosts, Coordinates, Costs, Matrix, Priced, Unrounded, with_costs};
use crate::greedy_edge_matching::greedy_edge_matching;
use crate::path::{Path, with_round_trip};
use crate::random::Random;
use crate::search::{Cooling, Search};
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error, Instance, Metric, Trip};

static GO: AtomicBool = AtomicBool::new(false);

/// How many moves exchanged how many edges.
type Exchanged = Cell<[usize; 6]>;

fn search(case: &Case, kicks: u64, seed: u64) -> Trip {
    let trip = case
        .instance
        .search(Limit::Kicks(kicks), seed, Some(1), &GO)
        .unwrap();
    case.check(&trip);
    trip
}

fn supported(case: &Case) -> bool {
    case.endpoints == EndpointMode::RoundTrip || case.costs.len() >= 6
}

fn symmetric_and_supported(case: &Case) -> bool {
    case.symmetric() && supported(case)
}

/// Runs the search step by step and compares each one with a full recalculation. `open` turns its
/// tour into the order that `case` asks for. Rounding errors come from numbers up to `largest`.
/// Every tour costs `added` more in `costs` than in `case`, without the prices that
/// [`Costs::cost_without_prices`] leaves out.
/// Returns the number of route kicks, and adds how many edges each move of the local search exchanged
/// to `exchanged`.
fn check_steps<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    open: impl Fn(Vec<usize>) -> Vec<usize>,
    largest: f64,
    added: f64,
    case: &Case,
    exchanged: &Exchanged,
) -> usize {
    let name = &case.name;
    let round_trip = case.endpoints == EndpointMode::RoundTrip;
    let order = |search: &Search<C>| open(search.order());
    let cost = |search: &Search<C>| {
        let order = order(search);
        // This fails if the locked edge is gone.
        assert!(
            round_trip || case.has_right_ends(&order),
            "{name}: {order:?}"
        );
        let mut cities = order.clone();
        cities.sort_unstable();
        assert!(
            cities.into_iter().eq(0..case.costs.len()),
            "{name}: {order:?}"
        );
        case.cost(&order)
    };
    let assert_change = |search: &Search<C>, before: f64| {
        let (after, change) = (cost(search), search.change());
        let rounding = 1e-12 * before.max(after).max(largest);
        assert!(
            (before + change - after).abs() <= rounding,
            "{name}: from {before} to {after}, but the change is {change}"
        );
        after
    };

    let count_exchanged = |before: &[u32], after: &[u32]| {
        let next = |order: &[u32], city: u32| {
            let place = order.iter().position(|&other| other == city).unwrap();
            order[(place + 1) % order.len()]
        };
        let kept = |&&city: &&u32| {
            let (now, then) = (next(after, city), next(before, city));
            now == then || (C::SYMMETRIC && next(before, now) == city)
        };
        let mut counts = exchanged.get();
        counts[before.len() - after.iter().filter(kept).count()] += 1;
        exchanged.set(counts);
    };

    let mut start = case.instance.greedy_edge_matching(&GO).unwrap().order;
    let long_edge = 5.0 * case.cost(&start) / costs.cities() as f64;
    if C::SYMMETRIC {
        start.extend((costs.real_cities()..costs.cities()).rev());
    } else {
        // Without reversals, the matrix of a path can have other cities.
        start = greedy_edge_matching(costs, EndpointMode::RoundTrip, &GO).unwrap();
    }
    // Matrices may hold prices, or one city for the two ends of a path. So their long edges are compared with a
    // search through the whole tour, by the same costs.
    let distance = |a: u32, b: u32| costs.cost_without_prices(a as usize, b as usize);
    let edges = |tour: &[u32]| -> Vec<[u32; 2]> {
        let next = tour.iter().cycle().skip(1);
        let edges = tour.iter().zip(next).map(|(&a, &b)| [a, b]);
        edges
            .filter(|&[a, b]| !costs.is_locked(a as usize, b as usize))
            .collect()
    };
    let tour: Vec<_> = start.iter().map(|&city| city as u32).collect();
    let total: f64 = edges(&tour).iter().map(|&[a, b]| distance(a, b)).sum();
    let limit = 5.0 * total / tour.len() as f64;
    let is_long_in_matrix = |&[a, b]: &[u32; 2]| {
        let real = |&&(_, other): &&(f64, u32)| Some(other as usize) != costs.dummy_city();
        let away = candidates.of(a).iter().filter(real);
        let from_a = away.map(|&(_, to)| distance(a, to));
        let to_b: Vec<_> = if C::SYMMETRIC {
            let away = candidates.of(b).iter().filter(real);
            away.map(|&(_, to)| distance(b, to)).collect()
        } else {
            let arcs = candidates.into(b).iter();
            arcs.map(|&(_, from)| distance(from, b)).collect()
        };
        let cheapest = [
            from_a.fold(f64::INFINITY, f64::min),
            to_b.into_iter().fold(f64::INFINITY, f64::min),
        ];
        (cheapest.iter()).all(|cheapest| distance(a, b) - cheapest > limit)
            && distance(a, b) > limit
    };
    let assert_long_edges = |search: &Search<C>| {
        if costs.coordinates().is_none() {
            // A search through the whole tour after every move takes too long for the largest cases.
            if costs.cities() > 100 {
                return;
            }
            let mut expected = edges(&search.tour().collect::<Vec<_>>());
            expected.retain(is_long_in_matrix);
            let mut listed = search.long_edges().to_vec();
            if C::SYMMETRIC {
                let edges = expected.iter_mut().chain(&mut listed);
                edges.for_each(|edge| edge.sort_unstable());
            }
            expected.sort_unstable();
            listed.sort_unstable();
            assert_eq!(listed, expected, "{name}");
            return;
        }
        let order: Vec<_> = order(search).into_iter().map(|city| city as u32).collect();
        let cost = |a: u32, b: u32| case.costs[a as usize][b as usize];
        let is_long = |&[a, b]: &[u32; 2]| {
            [a, b].into_iter().all(|city| {
                let candidates = candidates.of(city).iter().map(|&(_, other)| other);
                let real = candidates.filter(|&other| (other as usize) < case.costs.len());
                let cheapest = real.map(|other| cost(city, other));
                cost(a, b) - cheapest.fold(f64::INFINITY, f64::min) > long_edge
            })
        };
        // A path does not go back to its first city.
        let next = order
            .iter()
            .chain(&order[..usize::from(round_trip)])
            .skip(1);
        let mut expected: Vec<_> = order
            .iter()
            .zip(next)
            .map(|(&a, &b)| [a.min(b), a.max(b)])
            .filter(is_long)
            .collect();
        let sorted = |&[a, b]: &[u32; 2]| [a.min(b), a.max(b)];
        let mut listed: Vec<_> = search.long_edges().iter().map(sorted).collect();
        expected.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, expected, "{name}");
    };
    let mut random = Random(1);
    let mut search = Search::new(costs, candidates, start);
    search.find_long_edges(true);
    assert_long_edges(&search);
    let mut route_kicks = 0;
    // Enough to keep and undo both kinds of kick, but round trips are checked longer.
    for kick in 0..if round_trip { 30 } else { 12 } {
        let order: Vec<_> = search.tour().collect();
        let before = cost(&search);
        let mut now = before;
        if kick > 0 {
            // Keeps and undoes both kinds of kick.
            if kick % 4 < 2 {
                let possible = search.long_edges().len() >= if C::SYMMETRIC { 2 } else { 3 };
                let kicked = search.route_kick(&mut random);
                // Without reversals, two edges cannot be reconnected, and sometimes it chooses only two.
                assert!(kicked == possible || !C::SYMMETRIC && !kicked, "{name}");
                route_kicks += usize::from(kicked);
            } else {
                search.kick(&mut random);
            }
            now = assert_change(&search, before);
            assert_long_edges(&search);
        }
        while let Some(city) = search.next_in_queue() {
            let mut order: Vec<_> = search.tour().collect();
            while search.improve(city) {
                let after = assert_change(&search, before);
                let improved: Vec<_> = search.tour().collect();
                count_exchanged(&order, &improved);
                order = improved;
                assert!(after < now, "{name}: from {now} to {after}");
                now = after;
                assert_long_edges(&search);
            }
        }
        if kick % 2 == 0 {
            search.keep();
        } else {
            search.undo();
            assert!(search.tour().eq(order), "{name}");
        }
        assert_eq!(search.change(), 0.0);
        // The search leaves out the same prices.
        let kept = search.mean_edge() * costs.cities() as f64;
        let now = cost(&search) + added;
        let rounding = 1e-11 * now.max(largest);
        assert!((kept - now).abs() <= rounding, "{name}: {kept}, not {now}");
        assert_long_edges(&search);
    }
    route_kicks
}

#[test]
fn every_move_kick_and_undo_matches_a_full_recalculation() {
    let route_kicks = Cell::new(0);
    let exchanged = &Cell::new([0; 6]);
    let test = |case: &Case| {
        if symmetric_and_supported(case) {
            with_costs!(&case.instance.costs, costs => {
                with_round_trip!(costs, case.endpoints, tour_costs, open => {
                    let candidates = |costs: &dyn Fn(&mut Watch) -> Option<Candidates>| {
                        costs(&mut Watch::new(Limit::Kicks(0), &GO)).unwrap()
                    };
                    let plain = candidates(&|watch| Candidates::new(tour_costs, watch).unwrap());
                    let mut count = check_steps(tour_costs, &plain, open, 0.0, 0.0, case, exchanged);
                    if tour_costs.coordinates().is_some() {
                        let mut random = Random(2);
                        let prices = (0..tour_costs.cities()).map(|_| 100.0 * random.unit() - 50.0);
                        let priced = Priced::new(tour_costs, prices.collect());
                        let with_prices =
                            candidates(&|watch| Candidates::new(&priced, watch).unwrap());
                        count += check_steps(&priced, &with_prices, open, 50.0, 0.0, case, exchanged);
                    }
                    route_kicks.set(route_kicks.get() + count);
                })
            });
        }
    };
    for_each_case(4..=14, test);
    for_each_case(60..=60, test);
    assert!(route_kicks.get() > 100, "{}", route_kicks.get());
    // Moves of 2, 3 and 4 edges.
    assert_eq!(
        exchanged.get().map(|count| count > 0),
        [false, false, true, true, true, false]
    );
}

#[test]
fn every_move_without_reversals_matches_a_full_recalculation() {
    let route_kicks = Cell::new(0);
    let exchanged = &Cell::new([0; 6]);
    let test = |case: &Case| {
        let AnyCosts::Asymmetric(matrix) = &case.instance.costs else {
            return;
        };
        let ends = Ends::new(matrix, case.endpoints);
        let matrix = &ends.merged(working_copy(matrix, &ends, Vec::new()));
        if matrix.cities < 3 {
            return;
        }
        let (first, _) = GuidingPrices::of_assignment(matrix, &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let (guide, _) = first.improved(matrix, &mut watch).unwrap();
        let Guide {
            prices: improved,
            unit,
            ..
        } = guide;
        // Also with prices that say nothing, which leave the search much more to do.
        let none = GuidingPrices::new(matrix, vec![0.0; 2 * matrix.cities], &GO).unwrap();
        for prices in [improved, none] {
            let candidates = Candidates::from_arcs(&prices.cheapest);
            let costs = PricedArcs::new(matrix.clone(), prices.prices, unit, &GO).unwrap();
            let largest = costs.largest();
            let open = |order| ends.open_merged(order);
            let count = check_steps(&costs, &candidates, open, largest, 0.0, case, exchanged);
            route_kicks.set(route_kicks.get() + count);
        }
    };
    for_each_case(3..=14, test);
    for_each_case(60..=60, test);
    // The cases above have no long arcs.
    for seed in 0..5 {
        for endpoints in asymmetric::MODES {
            test(&asymmetric::with_ends(
                asymmetric::case("clusters", 100, seed),
                endpoints,
            ));
        }
    }
    assert!(route_kicks.get() > 100, "{}", route_kicks.get());
    // Moves of 3 and 5 edges.
    assert_eq!(
        exchanged.get().map(|count| count > 0),
        [false, false, false, true, false, true]
    );
}

/// The search with reversals knows only the mean of both directions and how much they differ. With
/// prices, that includes what they add at the ends of a path.
#[test]
fn every_move_with_reversals_matches_a_full_recalculation_in_asymmetric_instances() {
    fn check<const PATH: bool>(case: &Case, original: &Matrix<false>, exchanged: &Exchanged) {
        let mut random = Random(3);
        let cities = original.cities;
        let mut prices =
            |count: usize| -> Vec<_> { (0..count).map(|_| 9.0 * random.unit()).collect() };
        let (first, second) = (prices(2 * cities), prices(2 * cities));
        let one = Ends::new(original, case.endpoints);
        let merged = one.merged(working_copy(original, &one, Vec::new()));
        let guiding = prices(2 * merged.cities);
        let mut variants = vec![
            (one, prices_for_path(&first, &second, &one)),
            (one, one.prices_before_merging(&guiding)),
        ];
        if case.endpoints == EndpointMode::FreeEnds {
            let two = one.told_apart();
            variants.push((two, prices_for_path(&first, &second, &two)));
        }
        for (ends, prices) in variants {
            let mut matrix = working_copy(original, &ends, Vec::new());
            add_prices(&mut matrix, &prices, &GO).unwrap();
            // Every tour uses each price once. Those of the locked edge are 0.
            let added = prices.iter().sum();
            let costs = AveragedArcs::<PATH>::new(matrix, ends, &GO).unwrap();
            let mut watch = Watch::new(Limit::Kicks(0), &GO);
            let candidates = Candidates::new(&costs, &mut watch).unwrap().unwrap();
            let open = |order| ends.open(order);
            let largest = costs.largest();
            check_steps(&costs, &candidates, open, largest, added, case, exchanged);
        }
    }
    let exchanged = &Cell::new([0; 6]);
    let test = |case: &Case| {
        let AnyCosts::Asymmetric(matrix) = &case.instance.costs else {
            return;
        };
        if case.endpoints == EndpointMode::RoundTrip {
            check::<false>(case, matrix, exchanged);
        } else if (6..300).contains(&case.costs.len()) {
            check::<true>(case, matrix, exchanged);
        }
    };
    for_each_case(4..=14, test);
    // From 128 cities on, there are several blocks of running sums.
    for cities in [60, 150, 300] {
        for_each_case(cities..=cities, test);
    }
    // Moves of 2, 3 and 4 edges.
    assert_eq!(
        exchanged.get().map(|count| count > 0),
        [false, false, true, true, true, false]
    );
}

/// The dummy city is a candidate of all cities, and leads to both ends of the line.
#[test]
fn local_kicks_stay_local_despite_the_dummy_city() {
    let costs = Coordinates::<Unrounded>::new((0..2_000).map(|x| [x.into(), 0.0]).collect(), 2e3);
    let path = Path::anywhere(&costs);
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let candidates = Candidates::new(&path, &mut watch).unwrap().unwrap();
    let mut search = Search::new(&path, &candidates, (0..=2_000).collect());
    while search.next_in_queue().is_some() {}
    let mut random = Random(1);
    for _ in 0..1_000 {
        search.kick(&mut random);
        let changed = std::iter::from_fn(|| search.next_in_queue()).filter(|&city| city != 2_000);
        let changed: Vec<_> = changed.collect();
        let (first, last) = (changed.iter().min(), changed.iter().max());
        assert!(last.unwrap() - first.unwrap() < 200, "{changed:?}");
        search.undo();
    }
}

/// 400 cities on a line, visited in order, except that two of them have changed places. So four cities have a long
/// way to the next one.
#[test]
fn aimed_kicks_begin_at_badly_placed_cities_of_a_matrix() {
    const KICKS: usize = 10_000;
    fn share<C: Costs>(costs: &C, candidates: &Candidates, aim: bool) -> f64 {
        let mut order: Vec<_> = (0..costs.cities()).collect();
        order.swap(220, 300);
        let mut search = Search::new(costs, candidates, order);
        search.aim = aim;
        while search.next_in_queue().is_some() {}
        let random = &mut Random(1);
        let mut hits = 0;
        for _ in 0..KICKS {
            search.kick(random);
            let changed: Vec<_> = std::iter::from_fn(|| search.next_in_queue()).collect();
            let bad = |city: &u32| [219, 220, 299, 300].contains(city);
            hits += usize::from(changed.iter().any(bad));
            search.undo();
        }
        hits as f64 / KICKS as f64
    }
    let costs = (0..400).flat_map(|a| (0..400).map(move |b| f64::from(i32::abs(a - b))));
    let costs: Vec<f64> = costs.collect();
    let symmetric = Matrix::<true> {
        costs: costs.clone(),
        cities: 400,
        largest: 399.0,
    };
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let candidates = Candidates::new(&symmetric, &mut watch).unwrap().unwrap();
    // The worst of 8 random cities is one of these 4 with a probability of 1 - (396 / 400)^8 = 0.077, in half
    // of the kicks. That makes 0.038, less the kicks that hit them anyway.
    let aimed = share(&symmetric, &candidates, true) - share(&symmetric, &candidates, false);
    assert!((0.02..0.05).contains(&aimed), "{aimed}");

    let one_way = Matrix::<false> {
        costs,
        cities: 400,
        largest: 399.0,
    };
    let prices = GuidingPrices::new(&one_way, vec![0.0; 800], &GO).unwrap();
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let aimed = share(&one_way, &candidates, true) - share(&one_way, &candidates, false);
    assert!((0.02..0.05).contains(&aimed), "{aimed}");

    // The dummy city is the cheapest candidate of all, but it says nothing about how well a city is
    // placed. Half of the cities are far from all others, but nobody can do better there.
    let place = |city: i32| {
        f64::from(if city < 200 {
            1_000 * city
        } else {
            200_000 + city
        })
    };
    let costs = (0..400).flat_map(|a| (0..400).map(move |b| (place(a) - place(b)).abs()));
    let spread = Matrix::<true> {
        costs: costs.collect(),
        cities: 400,
        largest: 200_399.0,
    };
    let path = Path::anywhere(&spread);
    let candidates = Candidates::new(&path, &mut watch).unwrap().unwrap();
    let aimed = share(&path, &candidates, true) - share(&path, &candidates, false);
    assert!((0.02..0.05).contains(&aimed), "{aimed}");
}

/// The same with a dummy city for each end.
#[test]
fn kicks_stay_local_despite_two_dummy_cities() {
    let costs = (0..400).flat_map(|a| (0..400).map(move |b| f64::from(i32::abs(a - b))));
    let line = Matrix {
        costs: costs.collect(),
        cities: 400,
        largest: 399.0,
    };
    let ends = Ends::new(&line, EndpointMode::FreeEnds).told_apart();
    let costs = working_copy(&line, &ends, Vec::new());
    let costs = AveragedArcs::<true>::new(costs, ends, &GO).unwrap();
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let candidates = Candidates::new(&costs, &mut watch).unwrap().unwrap();
    let mut search = Search::new(&costs, &candidates, (0..400).chain([401, 400]).collect());
    while search.next_in_queue().is_some() {}
    let mut random = Random(1);
    for _ in 0..1_000 {
        search.kick(&mut random);
        let changed = std::iter::from_fn(|| search.next_in_queue()).filter(|&city| city < 400);
        let changed: Vec<_> = changed.collect();
        let (first, last) = (changed.iter().min(), changed.iter().max());
        assert!(last.unwrap() - first.unwrap() < 200, "{changed:?}");
        search.undo();
    }
}

#[test]
fn a_fixed_number_of_kicks_gives_the_same_result_twice() {
    for_each_case(60..=60, |case| {
        if supported(case) {
            assert_eq!(search(case, 50, 3), search(case, 50, 3), "{}", case.name);
        }
    });
}

/// The quality limit of the spec: the optimum may be missed at most twice as often as when this
/// test was written, or in 1 of 100 cases if that is more.
///
/// It is more in every endpoint mode. With `DASHING_SALESMAN_TEST_REPEATS=50`, 11 of 9,000 round
/// trips missed the optimum, and of 8,100 paths each, 17 with a fixed start and end, 18 with a fixed
/// start and 26 with free ends. The worst was 2.7% too long. Of 1,500 asymmetric round trips, 2
/// missed it, by at most 0.9%. Of 648 asymmetric paths with 8 repeats, it was 1, with a fixed start. Many
/// more kicks would hide a weaker local search.
#[test]
fn rarely_misses_the_optimum_of_small_instances() {
    const KICKS: u64 = 20;
    /// Swapping two stretches changes less than a kick in symmetric instances, and takes less time.
    const KICKS_ONE_WAY: u64 = 300;
    let counts = [const { Cell::new([0; 2]) }; 8];
    for_each_case(1..=14, |case| {
        if !supported(case) {
            return;
        }
        // Up to 14 cities, this is dynamic programming.
        let optimum = case.instance.solve(Duration::ZERO, 0, None, &GO).unwrap();
        let kicks = if case.symmetric() {
            KICKS
        } else {
            KICKS_ONE_WAY
        };
        let excess = search(case, kicks, 1).cost - optimum.cost;
        assert!(excess <= 0.05 * optimum.cost, "{}: {excess}", case.name);
        // The search ignores gains below 1e-7 mean edges, which matters if a tour needs missing
        // connections.
        if case.costs.len() >= 5 {
            let mode = match case.endpoints {
                EndpointMode::RoundTrip => 0,
                EndpointMode::FixedStartAndEnd { .. } => 1,
                EndpointMode::FixedStart { .. } => 2,
                EndpointMode::FreeEnds => 3,
            };
            let count = &counts[mode + if case.symmetric() { 0 } else { 4 }];
            let [cases, missed] = count.get();
            let miss = excess > 1e-7 * optimum.cost;
            count.set([cases + 1, missed + usize::from(miss)]);
        }
    });
    for [cases, missed] in counts.map(Cell::into_inner) {
        assert!(
            cases > 0 && missed <= cases / 100,
            "missed {missed} of {cases}"
        );
    }
}

/// Runs `test` on the exact distances between 200 cities, with candidates. Without `clusters`,
/// a tour has no long edges after the local search.
fn with_clusters(clusters: usize, test: impl Fn(&Coordinates<Unrounded>, &Candidates)) {
    let xy = random_places(200, clusters);
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
    let AnyCosts::Euclidean(costs) = &instance.unwrap().costs else {
        panic!("not the exact distances");
    };
    let candidates = Candidates::new(costs, &mut Watch::new(Limit::Kicks(0), &GO));
    test(costs, &candidates.unwrap().unwrap());
}

/// Routes between clusters that cost more only help if there is time to improve them.
#[test]
fn route_kicks_start_hotter_the_more_time_there_is_per_city() {
    with_clusters(40, |costs, candidates| {
        for (milliseconds, start, route_start) in [
            (0.0, 0.1, 0.1),
            (0.1, 0.1, 0.4),
            (0.5, 0.1, 2.0),
            (1.0, 0.1, 4.0),
            (5.0, 0.5, 4.0),
            (100.0, 1.0, 4.0),
        ] {
            let limit = Limit::Time {
                began: Instant::now(),
                budget: Duration::from_secs_f64(200.0 * milliseconds / 1e3),
            };
            let watch = &mut Watch::new(limit, &GO);
            let start_order = (0..200).collect();
            let (_, cooling) = Search::improved(costs, candidates, start_order, watch).unwrap();
            let found = [cooling.start, cooling.route_start];
            for (found, expected) in found.into_iter().zip([start, route_start]) {
                assert!((found - expected).abs() < 1e-9, "{milliseconds}: {found}");
            }
        }
    });
}

/// The temperature of route kicks is in mean edges, but the search without reversals measures in its own unit.
#[test]
fn route_kicks_on_matrices_are_as_hot_as_with_coordinates() {
    let line = |a: usize, b: usize| a.abs_diff(b) as f64;
    let costs: Vec<_> = (0..200)
        .flat_map(|a| (0..200).map(move |b| line(a, b)))
        .collect();
    // Goes there and back, so the mean edge is 199 / 100.
    let start: Vec<_> = (0..200)
        .step_by(2)
        .chain((1..200).step_by(2).rev())
        .collect();
    let starts = |search: &dyn Fn(&mut Watch) -> Cooling, route_kicks| {
        let (began, budget) = (Instant::now(), Duration::from_millis(100));
        let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
        watch.tricks.route_kicks = route_kicks;
        let cooling = search(watch);
        [cooling.start, cooling.route_start]
    };
    let assert_starts = |found: [f64; 2], expected: [f64; 2]| {
        for (found, expected) in found.into_iter().zip(expected) {
            assert!((found - expected).abs() < 1e-9, "{found}, not {expected}");
        }
    };

    let symmetric = Matrix::<true> {
        costs: costs.clone(),
        cities: 200,
        largest: 199.0,
    };
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let candidates = Candidates::new(&symmetric, &mut watch).unwrap().unwrap();
    let search = |watch: &mut Watch| {
        let search = Search::improved(&symmetric, &candidates, start.clone(), watch);
        search.unwrap().1
    };
    assert_starts(starts(&search, false), [0.3, 0.3]);
    // Half a millisecond per city, so half of 4.
    assert_starts(starts(&search, true), [0.3, 2.0]);

    let one_way = Matrix::<false> {
        costs,
        cities: 200,
        largest: 199.0,
    };
    let prices = GuidingPrices::new(&one_way, vec![0.0; 400], &GO).unwrap();
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let costs = PricedArcs::new(one_way, prices.prices, 5.0, &GO).unwrap();
    let search = |watch: &mut Watch| {
        let search = Search::improved(&costs, &candidates, start.clone(), watch);
        search.unwrap().1
    };
    assert_starts(starts(&search, false), [0.1, 0.1]);
    // Two mean edges in units of 5.
    assert_starts(starts(&search, true), [0.1, 2.0 * 1.99 / 5.0]);
}

#[test]
fn only_route_kicks_follow_their_temperature() {
    // How much dearer a tour gets at most while the temperature falls by a fifth.
    let rise = |clusters, route_start| {
        let highest = Cell::new(f64::NEG_INFINITY);
        with_clusters(clusters, |costs, candidates| {
            let watch = &mut Watch::new(Limit::Kicks(100), &GO);
            let start = (0..200).collect();
            let (mut search, cooling) = Search::improved(costs, candidates, start, watch).unwrap();
            let cooling = Cooling {
                start: 0.0,
                route_start,
                ..cooling
            };
            for seed in 0..5 {
                let before = search.mean_edge();
                let done = |left| left <= 0.8;
                let random = &mut Random(seed);
                search.run(cooling, 0, done, watch, random).unwrap();
                highest.set(highest.get().max(search.mean_edge() / before - 1.0));
            }
        });
        highest.get()
    };
    assert!(rise(40, 0.0) <= 1e-9);
    assert!(rise(40, 1e9) > 0.01);
    assert!(rise(0, 1e9) <= 1e-9);
}

/// With 1 million cities, remembering all of them took several GB.
#[test]
fn the_first_local_search_remembers_no_moves() {
    for_each_case(60..=60, |case| {
        if !symmetric_and_supported(case) {
            return;
        }
        with_costs!(&case.instance.costs, costs => {
            let mut watch = Watch::new(Limit::Kicks(0), &GO);
            let candidates = Candidates::new(costs, &mut watch).unwrap().unwrap();
            let mut search = Search::new(costs, &candidates, (0..60).collect());
            search.improve_all(&mut watch, true).unwrap();
            let improved: Vec<_> = search.tour().collect();
            search.undo();
            assert!(search.tour().eq(improved), "{}", case.name);
        });
    });
}

/// From a random order, one city can make many long moves in a row. At 100,000 cities, remembering those
/// took over 9 GB.
#[test]
fn a_bad_start_takes_little_memory() {
    let cities = 3_000;
    let costs = &Coordinates::<Unrounded>::new(random_places(cities, 0), 2e6);
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let candidates = &Candidates::new(costs, &mut watch).unwrap().unwrap();
    let mut order: Vec<_> = (0..cities).collect();
    Random(1).shuffle(&mut order);
    let mut search = Search::new(costs, candidates, order);
    let most = most_held(|| search.improve_all(&mut watch, true).unwrap());
    // One move writes less than the whole tour, with 4 bytes per city. The rest is room to grow.
    let per_city = most / cities as isize;
    assert!(per_city <= 40, "{per_city} bytes per city");
}

#[test]
fn stops_when_told_to_during_setup_and_search() {
    let stop = &AtomicBool::new(true);
    for_each_case(20..=20, |case| {
        if !symmetric_and_supported(case) {
            return;
        }
        with_costs!(&case.instance.costs, costs => {
            let mut stopped = Watch::new(Limit::Kicks(0), stop);
            assert_eq!(Candidates::new(costs, &mut stopped).err(), Some(Error::Stopped));

            let candidates = Candidates::new(costs, &mut Watch::new(Limit::Kicks(0), &GO));
            let candidates = candidates.unwrap().unwrap();
            let mut search = Search::new(costs, &candidates, (0..20).collect());
            let mut stopped = Watch::new(Limit::Kicks(0), stop);
            assert_eq!(search.improve_all(&mut stopped, false), Err(Error::Stopped));
        });
    });
}
