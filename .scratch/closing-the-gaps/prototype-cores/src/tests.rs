use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::EndpointMode;
use crate::candidates::Candidates;
use crate::costs::{Coordinates, Costs, ToNearest};
use crate::crossover::spread::{Plan, Spread, first_tours, planned_tours};
use crate::crossover::{Member, Stage};
use crate::error::Error;
use crate::random::Random;
use crate::search::find_order;
use crate::trip::order_cost;
use crate::watch::{Limit, Watch};
use crate::ways::{Eax, How, Searcher, Take, Way, seed_of, share, solve_costs};

const KICKS: u64 = 500;

fn cities(count: usize) -> Coordinates<ToNearest> {
    let random = &mut Random(7);
    let xy = (0..count).map(|_| [random.unit() * 1e5, random.unit() * 1e5]);
    Coordinates::new(xy.collect(), 2e5)
}

fn run(costs: &Coordinates<ToNearest>, way: Way, seed: u64) -> Vec<usize> {
    let stop = AtomicBool::new(false);
    let watch = &mut Watch::new(Limit::Kicks(KICKS), &stop);
    solve_costs(costs, How::Search(way), watch, seed).unwrap().0
}

fn library(costs: &Coordinates<ToNearest>, threads: usize, seed: u64) -> Vec<usize> {
    let stop = AtomicBool::new(false);
    let watch = &mut Watch::new(Limit::Kicks(KICKS), &stop);
    find_order(costs, EndpointMode::RoundTrip, threads, watch, seed).unwrap()
}

const ONE: Way = Way {
    searches: 1,
    threads: 1,
    rounds: 1,
    take: Take::Nothing,
};
const PIECES: Way = Way {
    threads: 4,
    rounds: 5,
    ..ONE
};

// One test per case, so that they run at the same time.
macro_rules! same_as_the_library {
    ($($name:ident: $way:expr, $seed:expr;)*) => {$(
        #[test]
        fn $name() {
            let costs = cities(1_000);
            assert_eq!(run(&costs, $way, $seed), library(&costs, $way.threads, $seed));
        }
    )*};
}
same_as_the_library! {
    one_core_is_the_library_1: ONE, 1;
    one_core_is_the_library_2: ONE, 2;
    pieces_are_the_library_1: PIECES, 1;
    pieces_are_the_library_2: PIECES, 2;
}

fn cost(costs: &Coordinates<ToNearest>, order: &[usize]) -> f64 {
    let mut sorted = order.to_vec();
    sorted.sort_unstable();
    assert!(sorted.into_iter().eq(0..costs.cities()), "not a tour");
    order_cost(costs, EndpointMode::RoundTrip, order)
}

/// `way` without sharing has to be as good as the best of its searches alone.
/// With this seed, that has to be another one than the first.
fn best_of_searches_alone(way: Way, seed: u64) {
    let costs = cities(1_000);
    let together = cost(&costs, &run(&costs, way, seed));
    let alone = Way { searches: 1, ..way };
    let alone: Vec<_> = (0..way.searches as u64)
        .map(|number| cost(&costs, &run(&costs, alone, seed_of(seed, number))))
        .collect();
    let best = alone.iter().copied().fold(f64::INFINITY, f64::min);
    assert!(best < alone[0], "take another seed: {alone:?}");
    assert_eq!(together, best);
}

#[test]
fn independent_searches_give_the_best_of_them() {
    best_of_searches_alone(Way { searches: 4, ..ONE }, 2);
}

#[test]
fn independent_searches_in_pieces_give_the_best_of_them() {
    best_of_searches_alone(
        Way {
            searches: 2,
            threads: 2,
            ..PIECES
        },
        7,
    );
}

/// Two searches on a square with a city in the middle of one side. The second one once had the shortest tour.
fn after_sharing(take: Take) -> Vec<f64> {
    let square = Coordinates::<ToNearest>::new(
        vec![[0., 0.], [100., 0.], [100., 100.], [0., 100.], [50., 0.]],
        200.0,
    );
    let [short, middle, long] = [
        vec![0, 4, 1, 2, 3],
        vec![0, 1, 4, 2, 3],
        vec![0, 2, 1, 3, 4],
    ];
    let mut searchers =
        [&middle, &long].map(|order| Searcher::new(&square, order.clone(), Random(1)));
    searchers[1].best = (400.0, short);
    share(&mut searchers, take);
    searchers
        .iter()
        .map(|searcher| {
            assert_eq!(searcher.cost, cost(&square, &searcher.order));
            searcher.cost
        })
        .collect()
}

#[test]
fn searches_take_over_what_they_should() {
    // By hand: 100 + 50 + 112 + 100 + 100, and 141 + 100 + 141 + 112 + 50.
    assert_eq!(after_sharing(Take::Nothing), [462.0, 544.0]);
    assert_eq!(after_sharing(Take::BestNow), [462.0, 462.0]);
    assert_eq!(after_sharing(Take::BestSoFar), [400.0, 400.0]);
}

#[test]
fn sharing_changes_the_search_and_gives_a_tour() {
    let costs = cities(400);
    for way in [
        Way {
            searches: 4,
            rounds: 20,
            ..ONE
        },
        Way {
            searches: 2,
            threads: 2,
            ..PIECES
        },
    ] {
        let tours = [Take::Nothing, Take::BestNow, Take::BestSoFar]
            .map(|take| run(&costs, Way { take, ..way }, 1));
        tours
            .iter()
            .for_each(|tour| assert!(cost(&costs, tour) > 0.0));
        assert!(tours[0] != tours[1] && tours[0] != tours[2]);
        assert_eq!(
            tours[1],
            run(
                &costs,
                Way {
                    take: Take::BestNow,
                    ..way
                },
                1
            ),
            "same seed"
        );
    }
}

fn seconds(seconds: f64) -> Limit {
    Limit::Time {
        began: Instant::now(),
        budget: Duration::from_secs_f64(seconds),
    }
}

/// The tours after some generations of both stages, in the order the population has them, and the first ones.
fn evolved(threads: usize) -> [Vec<Vec<u32>>; 2] {
    let costs = &cities(300);
    let stop = AtomicBool::new(false);
    let watch = &mut Watch::new(seconds(3_600.0), &stop);
    let candidates = &Candidates::new(costs, watch).unwrap().unwrap();
    let random = &mut Random(3);
    let first = Member::new(costs, (0..300).collect());
    let members = first_tours(
        costs,
        candidates,
        first,
        20,
        threads,
        watch.limit,
        &stop,
        random,
    )
    .unwrap();
    assert_eq!(members.len(), 20);
    let orders = |members: &[Member]| {
        members
            .iter()
            .map(|member| member.tour.order().to_vec())
            .collect()
    };
    let before = orders(&members);
    let mut population = Spread::new(costs, candidates, members, threads);
    for stage in [Stage::SingleLoops, Stage::Blocks] {
        assert_eq!(population.evolve(stage, 8, watch, random).unwrap(), 8);
    }
    for member in &population.members {
        let order: Vec<_> = member
            .tour
            .order()
            .iter()
            .map(|&city| city as usize)
            .collect();
        assert!((member.cost - cost(costs, &order)).abs() < 1e-3);
    }
    [before, orders(&population.members)]
}

#[test]
fn a_spread_eax_gives_the_same_tours_on_any_number_of_threads() {
    let one = evolved(1);
    let shortest = |tours: &[Vec<u32>]| {
        let costs = cities(300);
        let order = |tour: &Vec<u32>| tour.iter().map(|&city| city as usize).collect::<Vec<_>>();
        tours
            .iter()
            .map(|tour| cost(&costs, &order(tour)))
            .fold(f64::INFINITY, f64::min)
    };
    assert!(
        shortest(&one[1]) < shortest(&one[0]),
        "combining the tours helps"
    );
    for threads in [2, 4] {
        assert!(evolved(threads) == one, "{threads} threads");
    }
}

#[test]
fn a_spread_eax_ends_in_time_with_a_better_tour_than_the_local_search() {
    let costs = &cities(500);
    let stop = AtomicBool::new(false);
    let plan = Plan {
        threads: 4,
        time_per_tour: Duration::from_nanos(12_500),
    };
    let limit = seconds(2.0);
    let watch = &mut Watch::new(limit, &stop);
    let (order, generations) = solve_costs(costs, How::Eax(Eax::Spread(plan)), watch, 1).unwrap();
    let took = watch.now();
    assert!(
        took >= Duration::from_secs(2) && took < Duration::from_secs(4),
        "{took:?}"
    );
    assert!(generations > 0);
    assert!(cost(costs, &order) < cost(costs, &run(costs, Way { rounds: 0, ..ONE }, 1)));
}

#[test]
fn a_spread_eax_stops_when_told_to() {
    let costs = &cities(300);
    let stop = AtomicBool::new(true);
    let watch = Watch::new(seconds(3_600.0), &stop);
    let candidates = Candidates::new(
        costs,
        &mut Watch::new(Limit::Kicks(0), &AtomicBool::new(false)),
    );
    let candidates = &candidates.unwrap().unwrap();
    let first = || Member::new(costs, (0..300).collect());
    let made = first_tours(
        costs,
        candidates,
        first(),
        20,
        4,
        watch.limit,
        &stop,
        &mut Random(1),
    );
    assert_eq!(made.err(), Some(Error::Stopped));
    let mut population = Spread::new(costs, candidates, vec![first(), first()], 2);
    let evolved = population.evolve(Stage::SingleLoops, 8, &watch, &mut Random(1));
    assert_eq!(evolved, Err(Error::Stopped));
}

#[test]
fn the_number_of_tours_follows_the_planned_time_per_tour_and_city() {
    let planned = |seconds, cities, microseconds: f64| {
        planned_tours(
            Duration::from_secs(seconds),
            cities,
            Duration::from_secs_f64(microseconds / 1e6),
        )
    };
    // 30 s for 10,000 cities are 3 ms per city: 60 times 50 microseconds, and 240 times a quarter of that.
    assert_eq!(
        [planned(30, 10_000, 50.0), planned(30, 10_000, 12.5)],
        [60, 240]
    );
    assert_eq!(
        [planned(1, 10_000, 50.0), planned(1_000, 1_000, 50.0)],
        [20, 300]
    );
}
