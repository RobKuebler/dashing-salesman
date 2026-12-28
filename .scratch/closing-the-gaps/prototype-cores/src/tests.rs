use std::sync::atomic::AtomicBool;

use crate::EndpointMode;
use crate::costs::{Coordinates, Costs, ToNearest};
use crate::random::Random;
use crate::search::find_order;
use crate::trip::order_cost;
use crate::watch::{Limit, Watch};
use crate::ways::{Searcher, Take, Way, seed_of, share, solve_costs};

const KICKS: u64 = 500;

fn cities(count: usize) -> Coordinates<ToNearest> {
    let random = &mut Random(7);
    let xy = (0..count).map(|_| [random.unit() * 1e5, random.unit() * 1e5]);
    Coordinates::new(xy.collect(), 2e5)
}

fn run(costs: &Coordinates<ToNearest>, way: Way, seed: u64) -> Vec<usize> {
    let stop = AtomicBool::new(false);
    let watch = &mut Watch::new(Limit::Kicks(KICKS), &stop);
    solve_costs(costs, way, watch, seed).unwrap().0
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
