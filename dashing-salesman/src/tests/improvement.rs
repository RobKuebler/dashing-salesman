use std::sync::atomic::AtomicBool;

use super::cases::{Case, Random, for_each_case};
use crate::{EndpointMode, Error, Instance, Move, Trip};

type Method = fn(&Instance, &[usize], Move, &AtomicBool) -> Result<Trip, Error>;

const METHODS: [(&str, Method); 2] = [("swap", Instance::swap), ("two_opt", Instance::two_opt)];
const MOVES: [Move; 2] = [Move::Best, Move::First];

fn run(method: Method, instance: &Instance, order: &[usize], rule: Move) -> Trip {
    method(instance, order, rule, &AtomicBool::new(false)).unwrap()
}

/// A random order that fits the endpoint mode. Round trips begin at any city.
fn random_order(random: &mut Random, case: &Case) -> Vec<usize> {
    let cities = case.costs.len();
    let mut order: Vec<usize> = (0..cities).collect();
    for i in (1..cities).rev() {
        order.swap(i, random.whole(i + 1) as usize);
    }
    let mut put = |city: usize, at: usize| {
        let now = order.iter().position(|&c| c == city).unwrap();
        order.swap(now, at);
    };
    match case.endpoints {
        EndpointMode::FixedStart { start } => put(start, 0),
        EndpointMode::FixedStartAndEnd { start, end } => {
            put(start, 0);
            put(end, cities - 1);
        }
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
    }
    order
}

/// Every order one move away, worked out from the plain definition of the moves.
fn neighbours(method: &str, endpoints: EndpointMode, order: &[usize]) -> Vec<Vec<usize>> {
    let n = order.len();
    let round = endpoints == EndpointMode::RoundTrip;
    let (first, end) = match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => (0, n),
        EndpointMode::FixedStart { .. } => (1, n),
        EndpointMode::FixedStartAndEnd { .. } => (1, n.saturating_sub(1)),
    };
    let mut neighbours = Vec::new();
    for j in first..end {
        for i in first..j {
            let mut next = order.to_vec();
            if method == "swap" {
                next.swap(i, j);
            } else {
                next[i..=j].reverse();
                if round {
                    // Reversing the rest instead gives the same tour the other way round.
                    neighbours.push(next.iter().rev().copied().collect());
                }
            }
            neighbours.push(next);
        }
    }
    neighbours
}

/// The spec's tolerance, with room to spare.
fn tolerance(case: &Case, start: &[usize]) -> f64 {
    let largest = case.costs.iter().flatten().fold(0.0f64, |a, &b| a.max(b));
    2.0 * f64::max(
        1e-7 * case.cost(start) / start.len() as f64,
        1e-12 * largest,
    )
}

#[test]
fn leaves_no_improving_move() {
    let check = |case: &Case| {
        let mut random = Random(case.costs.len() as u64);
        let start = random_order(&mut random, case);
        for (name, method) in METHODS {
            for rule in MOVES {
                let trip = run(method, &case.instance, &start, rule);
                case.check(&trip);
                let tolerance = tolerance(case, &start);
                assert!(trip.cost <= case.cost(&start) + tolerance, "{}", case.name);
                for next in neighbours(name, case.endpoints, &trip.order) {
                    assert!(
                        case.cost(&next) >= trip.cost - tolerance,
                        "{name} {rule:?}, {}: {:?} beats {:?}",
                        case.name,
                        next,
                        trip.order
                    );
                }
            }
        }
    };
    for_each_case(1..=7, check);
    for_each_case(20..=20, check);
}

/// The user's notebook functions, corrected to check every pair of positions.
fn notebook(method: &str, case: &Case, start: &[usize], rule: Move) -> Vec<usize> {
    let mut best = start.to_vec();
    loop {
        let before = best.clone();
        let mut step = best.clone();
        for j in 0..best.len() {
            for i in 0..j {
                let mut next = best.clone();
                if method == "swap" {
                    next.swap(i, j);
                } else {
                    next[i..=j].reverse();
                }
                if case.cost(&next) < case.cost(&step) {
                    step = next;
                    if rule == Move::First {
                        best = step.clone();
                    }
                }
            }
        }
        best = step;
        if best == before {
            return best;
        }
    }
}

#[test]
fn matches_the_notebooks_on_whole_number_round_trips() {
    let mut random = Random(5);
    for repeat in 0..100 {
        let cities = 2 + repeat % 20;
        let mut costs = vec![vec![f64::NAN; cities]; cities];
        for a in 0..cities {
            for b in 0..a {
                costs[a][b] = random.whole(if repeat % 2 == 0 { 5 } else { 1000 });
                costs[b][a] = costs[a][b];
            }
        }
        let name = format!("repeat {repeat}");
        let case = Case::from_matrix(name, costs, EndpointMode::RoundTrip);
        let start = random_order(&mut random, &case);
        for (name, method) in METHODS {
            for rule in MOVES {
                let expected = case.instance.trip(notebook(name, &case, &start, rule));
                let trip = run(method, &case.instance, &start, rule);
                assert_eq!(trip, expected, "{name} {rule:?}, {}", case.name);
            }
        }
    }
}

#[test]
fn rejects_orders_that_do_not_fit() {
    let message = |endpoints, order: &[usize]| {
        let instance = Instance::from_matrix(vec![1.0; 16], endpoints).unwrap();
        let [a, b] = METHODS.map(|(_, method)| {
            method(&instance, order, Move::Best, &AtomicBool::new(false))
                .unwrap_err()
                .to_string()
        });
        assert_eq!(a, b);
        a
    };
    let round = EndpointMode::RoundTrip;
    assert_eq!(message(round, &[0, 1, 2]), "city 3 is missing from order");
    assert_eq!(message(round, &[]), "city 0 is missing from order");
    assert_eq!(
        message(round, &[0, 1, 2, 3, 0]),
        "city 0 appears twice in order"
    );
    assert_eq!(
        message(round, &[0, 1, 2, 4]),
        "order contains city 4, but the cities are numbered 0 to 3"
    );
    let ends = EndpointMode::FixedStartAndEnd { start: 1, end: 2 };
    assert_eq!(
        message(ends, &[0, 1, 3, 2]),
        "order begins at city 0, but the path's start is city 1"
    );
    assert_eq!(
        message(ends, &[1, 0, 2, 3]),
        "order ends at city 3, but the path's end is city 2"
    );
    assert_eq!(
        message(EndpointMode::FixedStart { start: 3 }, &[0, 1, 2, 3]),
        "order begins at city 0, but the path's start is city 3"
    );
}

#[test]
fn stops_when_told_to() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    for (_, method) in METHODS {
        let stopped = method(&instance, &[0, 1, 2], Move::Best, &AtomicBool::new(true));
        assert_eq!(stopped, Err(Error::Stopped));
    }
}
