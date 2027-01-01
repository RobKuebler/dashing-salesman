//! Calls the search directly, because `solve` uses dynamic programming for so few cities.

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, for_each_case};
use super::lower_bound::random_places;
use super::memory::most_held;
use crate::asymmetric::{
    AveragedArcs, Ends, Guide, GuidingPrices, PricedArcs, add_prices, prices_for_path, working_copy,
};
use crate::candidates::Candidates;
use crate::costs::{AnyCosts, Coordinates, Costs, Matrix, Priced, Rounding, Unrounded, with_costs};
use crate::greedy_edge_matching::greedy_edge_matching;
use crate::path::{Path, with_round_trip};
use crate::random::Random;
use crate::search::{Cooling, Search, find_order, with_errors};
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
    let assert_long_edges = |search: &Search<C>| {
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
            .filter(|edge| costs.coordinates().is_some() && is_long(edge))
            .collect();
        let sorted = |&[a, b]: &[u32; 2]| [a.min(b), a.max(b)];
        let mut listed: Vec<_> = search.long_edges().iter().map(sorted).collect();
        expected.sort_unstable();
        listed.sort_unstable();
        assert_eq!(listed, expected, "{name}");
    };
    let mut random = Random(1);
    let mut search = Search::new(costs, candidates, start);
    search.find_long_edges();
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
                let possible = search.long_edges().len() >= 2;
                assert_eq!(search.route_kick(&mut random), possible, "{name}");
                route_kicks += usize::from(possible);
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
    let exchanged = &Cell::new([0; 6]);
    let test = |case: &Case| {
        let AnyCosts::Asymmetric(matrix) = &case.instance.costs else {
            return;
        };
        let ends = Ends::new(matrix, case.endpoints);
        let matrix = &ends.merged(working_copy(matrix, &ends, Vec::new(), 1, &GO).unwrap());
        if matrix.cities < 3 {
            return;
        }
        let (first, _) = GuidingPrices::of_assignment(matrix, 1, &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let (guide, _) = first.improved(matrix, 1, &mut watch).unwrap();
        let Guide {
            prices: improved,
            unit,
            ..
        } = guide;
        // Also with prices that say nothing, which leave the search much more to do.
        let none = GuidingPrices::new(matrix, vec![0.0; 2 * matrix.cities], 1, &GO).unwrap();
        for prices in [improved, none] {
            let candidates = Candidates::from_arcs(&prices.cheapest);
            let costs = PricedArcs::new(matrix.clone(), prices.prices, unit, 1, &GO).unwrap();
            let largest = costs.largest();
            check_steps(
                &costs,
                &candidates,
                |order| ends.open_merged(order),
                largest,
                0.0,
                case,
                exchanged,
            );
        }
    };
    for_each_case(3..=14, test);
    for_each_case(60..=60, test);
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
        let merged = one.merged(working_copy(original, &one, Vec::new(), 1, &GO).unwrap());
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
            let mut matrix = working_copy(original, &ends, Vec::new(), 1, &GO).unwrap();
            add_prices(&mut matrix, &prices, 1, &GO).unwrap();
            // Every tour uses each price once. Those of the locked edge are 0.
            let added = prices.iter().sum();
            let costs = AveragedArcs::<PATH>::new(matrix, ends, 1, &GO).unwrap();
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
    let costs = working_copy(&line, &ends, Vec::new(), 1, &GO).unwrap();
    let costs = AveragedArcs::<true>::new(costs, ends, 1, &GO).unwrap();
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

/// Each edge gets at most 40% longer, so it never comes after one that is longer than that.
#[test]
fn wrong_distances_only_change_the_order_of_similar_edges() {
    with_clusters(0, |costs, candidates| {
        let edges = candidates.edges();
        let random = &mut Random(1);
        let [one, other] = [(); 2].map(|()| with_errors(costs, &edges, random));
        assert_ne!(one, other);
        let mut longest: f64 = 0.0;
        for [a, b] in &one {
            let length = costs.cost(*a as usize, *b as usize);
            assert!(longest <= 1.4 * length, "{longest} before {length}");
            longest = longest.max(length);
        }
        let sorted = |mut edges: Vec<[u32; 2]>| {
            edges.sort_unstable();
            edges
        };
        assert_eq!(sorted(one), sorted(edges));
    });
}

/// Panics once in the middle of the search, on one of the threads.
struct Panics;

static CALLS_BEFORE_PANIC: AtomicUsize = AtomicUsize::new(100_000);

impl Rounding for Panics {
    fn round(distance: f64) -> f64 {
        // Only the threads of the search have no name.
        if thread::current().name().is_none()
            && CALLS_BEFORE_PANIC.fetch_sub(1, Ordering::Relaxed) == 1
        {
            panic!("this panic belongs to the test");
        }
        distance
    }
}

/// The other threads would go on forever.
#[test]
fn a_panic_on_one_thread_ends_the_call() {
    let costs = Coordinates::<Panics>::new(random_places(300, 0), 2e6);
    let result = catch_unwind(AssertUnwindSafe(|| {
        let watch = &mut Watch::new(Limit::Kicks(u64::MAX), &GO);
        find_order(&costs, EndpointMode::RoundTrip, 3, watch, 1)
    }));
    let message = result.unwrap_err();
    assert_eq!(
        message.downcast_ref(),
        Some(&"this panic belongs to the test")
    );
}
