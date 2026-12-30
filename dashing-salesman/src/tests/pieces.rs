//! Several threads for one tour, and for one tour each. `solve` only cuts tours from 10,000 cities on, so most
//! tests call that directly.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::Random as Coordinate;
use crate::candidates::Candidates;
use crate::costs::{Coordinates, Costs, Priced, Rounding, ToNearest, Unrounded, Up};
use crate::crossover::random_order;
use crate::greedy_edge_matching::greedy_edge_matching;
use crate::path::{Path, with_round_trip};
use crate::pieces::{improve_pieces, search_in_pieces};
use crate::random::Random;
use crate::search::{Cooling, Search, find_order};
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error};

static GO: AtomicBool = AtomicBool::new(false);
const ENDPOINT_MODES: [EndpointMode; 4] = [
    EndpointMode::RoundTrip,
    EndpointMode::FixedStartAndEnd { start: 7, end: 3 },
    EndpointMode::FixedStart { start: 7 },
    EndpointMode::FreeEnds,
];

/// Cities all over the place, in 5 clusters, in 7 places, and on a line.
fn instances(cities: usize) -> [Vec<[f64; 2]>; 4] {
    let mut random = Coordinate(cities as u64);
    let centers = [0; 5].map(|_| [0; 2].map(|_| random.up_to(1e6)));
    let mut place = |city: usize| [0; 2].map(|axis| random.up_to(1e6) + (axis * city) as f64);
    let anywhere = (0..cities).map(&mut place).collect();
    let clusters = (0..cities).map(|city| {
        let ([x, y], [dx, dy]) = (centers[city % 5], place(city));
        [x + dx / 100.0, y + dy / 100.0]
    });
    let clusters = clusters.collect();
    let few_places = (0..cities).map(|city| [(city % 7) as f64, 0.0]).collect();
    let line = (0..cities).map(|city| [city as f64, 0.0]).collect();
    [anywhere, clusters, few_places, line]
}

fn costs_of<R: Rounding>(xy: &[[f64; 2]]) -> Coordinates<R> {
    Coordinates::new(xy.to_vec(), 2e6)
}

fn solve<R: Rounding>(
    xy: &[[f64; 2]],
    threads: usize,
    limit: Limit,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    solve_with::<R>(xy, EndpointMode::RoundTrip, threads, limit, stop)
}

fn solve_with<R: Rounding>(
    xy: &[[f64; 2]],
    endpoints: EndpointMode,
    threads: usize,
    limit: Limit,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let watch = &mut Watch::new(limit, stop);
    find_order(&costs_of::<R>(xy), endpoints, threads, watch, 1)
}

/// The same as [`solve_with`], but in pieces and without combining tours.
fn in_pieces<R: Rounding>(
    xy: &[[f64; 2]],
    endpoints: EndpointMode,
    threads: usize,
    limit: Limit,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let real = &costs_of::<R>(xy);
    with_round_trip!(real, endpoints, costs, open => {
        let priced = &priced(costs);
        let watch = &mut Watch::new(limit, stop);
        let candidates = Candidates::new(priced, watch)?.expect("there is enough time");
        let start = random_order(costs, &mut Random(2));
        let random = &mut Random(1);
        search_in_pieces(priced, &candidates, start, threads, cooling(1.0), watch, random).map(open)
    })
}

fn check_order(order: &[usize], endpoints: EndpointMode, cities: usize) {
    assert!(sorted(order).into_iter().eq(0..cities));
    let (first, last) = (order[0], order[cities - 1]);
    match endpoints {
        EndpointMode::FixedStartAndEnd { start, end } => assert_eq!([first, last], [start, end]),
        EndpointMode::FixedStart { start } => assert_eq!(first, start),
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
    }
}

fn cost(costs: &impl Costs, order: &[usize]) -> f64 {
    let next = order.iter().cycle().skip(1);
    let edges = order.iter().zip(next);
    edges.map(|(&a, &b)| costs.cost_without_prices(a, b)).sum()
}

fn sorted(order: &[usize]) -> Vec<usize> {
    let mut cities = order.to_vec();
    cities.sort_unstable();
    cities
}

fn priced<C: Costs>(costs: &C) -> Priced<'_, C> {
    let mut random = Random(2);
    let prices = (0..costs.cities()).map(|_| 1e4 * random.unit());
    Priced::new(costs, prices.collect())
}

/// Always at the same temperature, in mean edges.
fn cooling(start: f64) -> Cooling {
    Cooling {
        began: Duration::ZERO,
        start,
        route_start: start,
    }
}

fn check_pieces<R: Rounding>(xy: &[[f64; 2]], threads: usize, order: &[usize]) {
    let costs = &costs_of::<R>(xy);
    let priced = &priced(costs);
    let watch = &mut Watch::new(Limit::Kicks(100), &GO);
    let candidates = Candidates::new(priced, watch).unwrap().unwrap();
    // At half of the time, and only gains count.
    let (random, cold) = (&mut Random(3), cooling(1e-9));
    let pieces = improve_pieces(
        priced,
        &candidates,
        order,
        threads,
        cold,
        20,
        0.5,
        watch,
        random,
    );
    let (found, kicks) = pieces.unwrap();
    assert_eq!(kicks, 50);
    assert_eq!(found.len(), xy.len());
    for piece in 0..threads {
        let cut = |piece| piece * xy.len() / threads;
        let range = cut(piece)..cut(piece + 1);
        let (before, after) = (&order[range.clone()], &found[range]);
        assert_eq!(sorted(before), sorted(after));
        assert_eq!((before[0], before.last()), (after[0], after.last()));
    }
    let (before, after) = (cost(costs, order), cost(costs, &found));
    assert!(after <= before * (1.0 + 1e-12), "from {before} to {after}");
}

#[test]
fn pieces_keep_their_cities_and_ends_and_get_cheaper() {
    for (cities, threads) in [(10, 1), (20, 2), (97, 4), (300, 7), (300, 30)] {
        for xy in instances(cities) {
            let mut order: Vec<_> = (0..cities).collect();
            check_pieces::<Unrounded>(&xy, threads, &order);
            check_pieces::<ToNearest>(&xy, threads, &order);
            check_pieces::<Up>(&xy, threads, &order);
            // Cities with similar numbers then lie in different pieces.
            order.sort_by_key(|city| (city * 37) % 101);
            check_pieces::<Unrounded>(&xy, threads, &order);
        }
    }
}

#[test]
fn pieces_keep_the_candidates_inside_and_get_others_close_by() {
    for (cities, count) in [(300, 100), (300, 10)] {
        // On a circle, the ends of a piece with 100 cities are close together.
        let circle = (0..cities).map(|city| {
            let angle = std::f64::consts::TAU * city as f64 / cities as f64;
            [1e6 * angle.cos(), 1e6 * angle.sin()]
        });
        for xy in instances(cities).into_iter().chain([circle.collect()]) {
            let costs = &costs_of::<Unrounded>(&xy);
            let priced = &priced(costs);
            let watch = &mut Watch::new(Limit::Kicks(0), &GO);
            let whole = Candidates::new(priced, watch).unwrap().unwrap();
            // Every third city from the back, so that own numbers and places differ.
            let inside: Vec<_> = (0..count as u32).map(|number| 3 * number).collect();
            let order: Vec<_> = (0..count).rev().collect();
            let (part, prices) = priced.part(&inside);
            let part = &Priced::new(&part, prices);
            let path = &Path::between(part, count - 1, 0);
            let number =
                |city: u32| (city % 3 == 0 && city < 3 * count as u32).then_some(city as usize / 3);
            let piece = whole.within(path, &inside, number, &order);
            for city in 0..count {
                let row = piece.of(city as u32);
                assert_eq!(row.len(), 8);
                assert!(row.is_sorted_by(|a, b| a.0 <= b.0));
                let others: Vec<_> = row.iter().map(|&(_, other)| other as usize).collect();
                let locked = [count - 1, 0].contains(&city).then(|| count - 1 - city);
                for (i, &(cost, other)) in row.iter().enumerate() {
                    let other = other as usize;
                    assert!(
                        other != city && Some(other) != locked && !others[..i].contains(&other)
                    );
                    assert_eq!(cost, priced.cost(3 * city, 3 * other));
                }
                let kept = whole
                    .of(3 * city as u32)
                    .iter()
                    .filter_map(|&(_, other)| number(other));
                let kept: Vec<_> = kept.filter(|&other| Some(other) != locked).collect();
                assert!(kept.iter().all(|other| others.contains(other)));
                // Everything else is at most 8 steps away, or 9 with the locked edge between.
                let far = |other: &&usize| !kept.contains(other) && other.abs_diff(city) > 9;
                assert_eq!(others.iter().find(far), None);
            }
        }
    }
}

#[test]
fn every_piece_has_its_own_seed() {
    // Three times the same 200 cities, far apart.
    let [xy, ..] = instances(200);
    let copies = (0..600).map(|city| {
        let [x, y] = xy[city % 200].map(f64::floor);
        [x + 1e8 * (city / 200) as f64, y]
    });
    let costs = &Coordinates::<Unrounded>::new(copies.collect(), 3e8);
    let priced = &Priced::new(costs, vec![0.0; 600]);
    // More would lead to the best order each time.
    let watch = &mut Watch::new(Limit::Kicks(1), &GO);
    // All of the same copy, so that the copies do not differ.
    let nearest = |city: usize| {
        let first = city - city % 200;
        let mut others: Vec<_> = (first..first + 200)
            .filter(|&other| other != city)
            .collect();
        others.sort_by(|&a, &b| priced.cost(city, a).total_cmp(&priced.cost(city, b)));
        others.truncate(8);
        others
    };
    let candidates = Candidates::starting_with(priced, nearest, watch);
    let candidates = candidates.unwrap().unwrap();
    let order: Vec<_> = (0..600).collect();
    let (random, cold) = (&mut Random(3), cooling(1e-9));
    let found = improve_pieces(priced, &candidates, &order, 3, cold, 0, 0.0, watch, random);
    let (found, _) = found.unwrap();
    let mut copies: Vec<Vec<_>> = (found.chunks(200))
        .map(|piece| piece.iter().map(|city| city % 200).collect())
        .collect();
    copies.sort_unstable();
    copies.dedup();
    assert_eq!(copies.len(), 3);
}

/// With fewer than 8 candidates for each city, the search would mix up their costs. It then repairs a
/// kick without end, and remembers every step of that until the memory is full.
#[test]
#[should_panic(expected = "a piece needs at least 10 cities")]
fn refuses_pieces_that_are_too_small() {
    let [xy, ..] = instances(29);
    let _ = in_pieces::<Unrounded>(&xy, EndpointMode::RoundTrip, 3, Limit::Kicks(5), &GO);
}

/// The first piece is a millionth of the size of the second one. Compared to the whole tour, all of
/// its edges cost nothing, so it accepts every kick.
#[test]
fn all_pieces_measure_in_mean_edges_of_the_whole_tour() {
    let [xy, ..] = instances(100);
    let good = solve::<Unrounded>(&xy, 1, Limit::Kicks(200), &GO).unwrap();
    let small = xy.iter().map(|&place| place.map(|x| x / 1e6));
    let large = xy.iter().map(|&[x, y]| [x + 1e7, y]);
    let costs = &Coordinates::<Unrounded>::new(small.chain(large).collect(), 2e7);
    let priced = &Priced::new(costs, vec![0.0; 200]);
    let watch = &mut Watch::new(Limit::Kicks(100), &GO);
    let candidates = Candidates::new(priced, watch).unwrap().unwrap();
    let order = [good.clone(), good.iter().map(|city| city + 100).collect()].concat();
    let (random, cool) = (&mut Random(3), cooling(1e-3));
    let found = improve_pieces(priced, &candidates, &order, 2, cool, 0, 0.5, watch, random);
    let (found, _) = found.unwrap();
    let growth = |piece: std::ops::Range<usize>| {
        let cost = |order: &[usize]| {
            let edges = order.windows(2).map(|edge| costs.cost(edge[0], edge[1]));
            edges.sum::<f64>()
        };
        cost(&found[piece.clone()]) / cost(&order[piece])
    };
    let [small, large] = [growth(0..100), growth(100..200)];
    assert!(small > 1.01 && large < 1.001, "{small} and {large}");
}

#[test]
fn long_edges_of_a_piece_are_long_for_the_whole_tour() {
    let [_, clusters, ..] = instances(100);
    let costs = &costs_of::<Unrounded>(&clusters);
    let watch = &mut Watch::new(Limit::Kicks(0), &GO);
    let candidates = Candidates::new(costs, watch).unwrap().unwrap();
    // One cluster after the other.
    let mut order: Vec<_> = (0..100).collect();
    order.sort_by_key(|city| city % 5);
    let mut search = Search::new(costs, &candidates, order);
    search.find_long_edges();
    assert!(!search.long_edges().is_empty());
    // The other 100 edges are much longer.
    search.belongs_to(1e9, 200);
    search.find_long_edges();
    assert!(search.long_edges().is_empty());
}

/// With 2 kicks, the pieces get one in the first round and one in the third, and the whole tour gets
/// none. So if the cuts stayed in one place, no edge there could change.
#[test]
fn every_round_cuts_at_new_places() {
    let [xy, ..] = instances(300);
    let costs = &costs_of::<Unrounded>(&xy);
    // The first or last piece of a path can be half as long as the others, but needs 10 cities.
    check_cuts_move(costs, 30);
    check_cuts_move(&Path::between(costs, 0, 299), 15);
    check_cuts_move(&Path::from(costs, 0), 15);
    check_cuts_move(&Path::anywhere(costs), 15);
}

/// `costs` must have 300 real cities.
fn check_cuts_move<C: Costs>(costs: &C, threads: usize) {
    let priced = &priced(costs);
    let watch = &mut Watch::new(Limit::Kicks(2), &GO);
    let candidates = Candidates::new(priced, watch).unwrap().unwrap();
    let start: Vec<_> = (0..costs.cities()).collect();
    let (random, cold) = (&mut Random(1), cooling(1e-9));
    let order = search_in_pieces(priced, &candidates, start, threads, cold, watch, random);
    let order = order.unwrap();
    let next = order.iter().cycle().skip(1);
    let edges: Vec<_> = order.iter().zip(next).map(|(&a, &b)| [a, b]).collect();
    let kept = |cut: &usize| {
        let edge = [(cut + 299) % 300, *cut];
        edges.contains(&edge) || edges.contains(&[edge[1], edge[0]])
    };
    let count = (0..300).step_by(300 / threads).filter(kept).count();
    assert!(count * 6 < threads * 5, "{count} of {threads}");
}

/// The round trip behind a path begins with its real cities, the dummy city comes last, and the
/// locked edge joins the last city to the first.
fn check_pieces_of_a_path<C: Costs>(costs: &C, order: &[usize]) {
    let priced = &priced(costs);
    let watch = &mut Watch::new(Limit::Kicks(100), &GO);
    let candidates = Candidates::new(priced, watch).unwrap().unwrap();
    let (random, cold) = (&mut Random(3), cooling(1e-9));
    let (found, kicks) =
        improve_pieces(priced, &candidates, order, 4, cold, 0, 0.5, watch, random).unwrap();
    assert_eq!(kicks, 50);
    assert_eq!(sorted(&found), sorted(order));
    // Where the path begins and ends, and what lies between its end and its start, stays the same.
    let real = costs.real_cities();
    assert_eq!(found[0], order[0]);
    assert_eq!(found[real - 1..], order[real - 1..]);
    let (before, after) = (cost(costs, order), cost(costs, &found));
    assert!(after < before, "from {before} to {after}");
}

#[test]
fn pieces_of_a_path_leave_out_the_dummy_city_and_the_locked_edge() {
    for xy in &instances(100)[..2] {
        let costs = &costs_of::<Unrounded>(xy);
        let path: Vec<_> = (0..100).map(|city| (city * 37) % 100).collect();
        let with_dummy = [&path[..], &[100]].concat();
        check_pieces_of_a_path(&Path::between(costs, path[0], path[99]), &path);
        check_pieces_of_a_path(&Path::from(costs, path[0]), &with_dummy);
        // The same path backwards.
        check_pieces_of_a_path(&Path::from(costs, path[99]), &with_dummy);
        check_pieces_of_a_path(&Path::anywhere(costs), &with_dummy);
    }
}

/// The way from the end of the path back to its start costs far more than all others.
struct DearWayBack;

impl Rounding for DearWayBack {
    fn round(distance: f64) -> f64 {
        if distance > 2.9e6 { 1e15 } else { distance }
    }
}

#[test]
fn what_the_locked_edge_costs_does_not_matter_to_the_pieces() {
    fn improve<R: Rounding>(xy: &[[f64; 2]], start: Vec<usize>) -> Vec<usize> {
        let costs = &Coordinates::<R>::new(xy.to_vec(), 3e6);
        let path = &Path::between(costs, 0, 99);
        let priced = &Priced::new(path, vec![0.0; 100]);
        let watch = &mut Watch::new(Limit::Kicks(100), &GO);
        let candidates = Candidates::new(priced, watch).unwrap().unwrap();
        let (random, warm) = (&mut Random(3), cooling(0.1));
        search_in_pieces(priced, &candidates, start, 3, warm, watch, random).unwrap()
    }
    let [mut xy, ..] = instances(100);
    (xy[0], xy[99]) = ([-1e6, 5e5], [2e6, 5e5]);
    // The search may have turned the path around, so that it begins at its end.
    for start in [(0..100).collect(), (0..100).rev().collect::<Vec<_>>()] {
        let order = improve::<DearWayBack>(&xy, start.clone());
        assert_eq!(order, improve::<Unrounded>(&xy, start));
    }
}

/// Some costs take longer than others, so the threads finish in any order.
struct Uneven;

impl Rounding for Uneven {
    fn round(distance: f64) -> f64 {
        static CALLS: AtomicUsize = AtomicUsize::new(0);
        if CALLS.fetch_add(1, Ordering::Relaxed) % 5_000 == 0 {
            thread::sleep(Duration::from_millis(1));
        }
        distance
    }
}

#[test]
fn a_fixed_number_of_kicks_and_threads_gives_the_same_result_twice() {
    for xy in instances(300) {
        for ends in ENDPOINT_MODES {
            // Down to fewer kicks than there are steps.
            for kicks in [0, 1, 3, 200] {
                let limit = Limit::Kicks(kicks);
                let whole = [solve_with::<Unrounded>, solve_with::<Uneven>];
                let pieces = [in_pieces::<Unrounded>, in_pieces::<Uneven>];
                for [search, uneven] in [whole, pieces] {
                    let order = search(&xy, ends, 3, limit, &GO).unwrap();
                    check_order(&order, ends, 300);
                    assert_eq!(uneven(&xy, ends, 3, limit, &GO), Ok(order));
                }
            }
        }
    }
}

/// So hot that every kick counts, until the last one.
#[test]
fn never_returns_a_worse_tour_than_the_one_before_the_pieces() {
    for xy in instances(200) {
        let costs = &costs_of::<Unrounded>(&xy);
        let priced = &priced(costs);
        for kicks in [2, 50, 200] {
            let watch = &mut Watch::new(Limit::Kicks(kicks), &GO);
            let start = find_order(costs, EndpointMode::RoundTrip, 1, watch, 1).unwrap();
            let candidates = Candidates::new(priced, watch).unwrap().unwrap();
            let before = cost(costs, &start);
            let (random, hot) = (&mut Random(1), cooling(1e9));
            let order =
                search_in_pieces(priced, &candidates, start, 3, hot, watch, random).unwrap();
            assert!(sorted(&order).into_iter().eq(0..200));
            assert!(cost(costs, &order) <= before * (1.0 + 1e-12));
        }
    }
}

/// There is no time to build even one more tour of so many cities, so combining returns the first one.
#[test]
fn kicking_and_combining_returns_the_better_result() {
    let [xy, ..] = instances(10_000);
    let costs = &costs_of::<Unrounded>(&xy);
    let candidates = Candidates::new(costs, &mut Watch::new(Limit::Kicks(0), &GO));
    let candidates = &candidates.unwrap().unwrap();
    let greedy = greedy_edge_matching(costs, EndpointMode::RoundTrip, &GO).unwrap();
    let no_limit = &mut Watch::new(Limit::Kicks(0), &GO);
    let (search, _) = Search::improved(costs, candidates, greedy, no_limit).unwrap();
    let order = search.order();
    // Cold kicks only make the tour shorter. Hot ones ruin it.
    for (start, kicks_win) in [(1e-9, true), (1e9, false)] {
        let mut search = Search::new(costs, candidates, order.clone());
        search.skip_local_search();
        let (began, budget) = (Instant::now(), Duration::from_millis(100));
        let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
        let found = search.kick_and_combine(cooling(start), 2, watch, &mut Random(1));
        let change = cost(costs, &found.unwrap()) / cost(costs, &order) - 1.0;
        if kicks_win {
            assert!(change < -1e-9, "{change}");
        } else {
            assert!(change.abs() < 1e-9, "{change}");
        }
    }
}

#[test]
fn the_time_budget_and_the_stop_flag_end_all_threads() {
    let [xy, ..] = instances(300);
    let round_trip = EndpointMode::RoundTrip;
    for search in [solve_with::<Unrounded>, in_pieces::<Unrounded>] {
        let (began, budget) = (Instant::now(), Duration::from_millis(500));
        let limit = Limit::Time { began, budget };
        let order = search(&xy, round_trip, 3, limit, &GO).unwrap();
        assert!(sorted(&order).into_iter().eq(0..300));
        let elapsed = began.elapsed();
        assert!(budget <= elapsed && elapsed < 2 * budget, "{elapsed:?}");

        let (xy, stop) = (&xy, &AtomicBool::new(false));
        let began = Instant::now();
        // With so much time, `solve_with` would combine tours.
        let endless = Limit::Kicks(u64::MAX);
        let result = thread::scope(|scope| {
            let search = scope.spawn(move || search(xy, round_trip, 3, endless, stop));
            // By now, all threads search.
            thread::sleep(budget);
            stop.store(true, Ordering::Relaxed);
            search.join().unwrap()
        });
        assert_eq!(result, Err(Error::Stopped));
        assert!(began.elapsed() < 2 * budget);
    }
}

/// Panics once in the middle of the search, on one of the threads.
struct Panics;

static CALLS_BEFORE_PANIC: AtomicUsize = AtomicUsize::new(0);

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

#[test]
fn a_panic_on_one_thread_ends_the_call() {
    let [xy, ..] = instances(300);
    let began = Instant::now();
    for search in [solve_with::<Panics>, in_pieces::<Panics>] {
        CALLS_BEFORE_PANIC.store(100_000, Ordering::Relaxed);
        let limit = Limit::Kicks(u64::MAX);
        let result = catch_unwind(AssertUnwindSafe(|| {
            search(&xy, EndpointMode::RoundTrip, 3, limit, &GO)
        }));
        let message = result.unwrap_err();
        assert_eq!(
            message.downcast_ref(),
            Some(&"this panic belongs to the test")
        );
    }
    assert!(began.elapsed() < Duration::from_secs(30));
}
