use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::cases::{Random, assert_close, for_each_case, for_each_permutation};
use crate::Error;
use crate::assignment::{Assignment, assignment};
use crate::costs::Matrix;

static GO: AtomicBool = AtomicBool::new(false);

fn matrix(cities: usize, mut cost: impl FnMut(usize, usize) -> f64) -> Matrix<false> {
    let mut costs = vec![f64::NAN; cities * cities];
    let mut largest = 0.0;
    for from in 0..cities {
        for to in (0..cities).filter(|&to| to != from) {
            costs[from * cities + to] = cost(from, to);
            largest = costs[from * cities + to].max(largest);
        }
    }
    Matrix {
        costs,
        cities,
        largest,
    }
}

pub fn cheapest_by_brute_force(costs: &[f64], cities: usize) -> f64 {
    let mut lowest = f64::INFINITY;
    for_each_permutation(&mut (0..cities).collect(), 0, &mut |next| {
        let mut pairs = next.iter().enumerate();
        if pairs.all(|(from, &to)| from != to) {
            lowest = lowest.min(cost_of(costs, cities, next.iter().copied()));
        }
    });
    lowest
}

fn cost_of(costs: &[f64], cities: usize, next: impl Iterator<Item = usize>) -> f64 {
    next.enumerate()
        .map(|(from, to)| costs[from * cities + to])
        .sum()
}

/// Checks everything about an assignment that does not need the optimum: that it is one, and that
/// its prices prove its cost.
fn solved(costs: &Matrix<false>, whole: bool, name: &str) -> Assignment {
    let found = assignment(costs, 1, &GO).unwrap();
    let cities = costs.cities;
    let next = || found.next.iter().map(|&city| city as usize);
    let mut entered: Vec<_> = next().collect();
    entered.sort_unstable();
    assert!(
        entered.into_iter().eq(0..cities),
        "{name}: {:?}",
        found.next
    );
    assert!(next().enumerate().all(|(from, to)| from != to), "{name}");
    assert_eq!(found.cost, cost_of(&costs.costs, cities, next()), "{name}");

    let (leaving, entering) = found.prices.split_at(cities);
    let sizes = found.prices.iter().map(|price| price.abs());
    let rounding = if whole {
        0.0
    } else {
        1e-15 * sizes.sum::<f64>()
    };
    for (from, leaving) in leaving.iter().enumerate() {
        for to in (0..cities).filter(|&to| to != from) {
            let priced = costs.costs[from * cities + to] + (leaving + entering[to]);
            assert!(priced >= -rounding, "{name}: {from} to {to} costs {priced}");
        }
    }
    let bound = found.bound(whole);
    assert!(bound <= found.cost, "{name}: {bound} > {}", found.cost);
    if whole {
        assert_eq!(bound, found.cost, "{name}");
    } else {
        assert_close(bound, found.cost, name);
    }
    found
}

#[test]
fn is_as_cheap_as_brute_force() {
    for_each_case(2..=7, |case| {
        let costs = matrix(case.costs.len(), |from, to| case.costs[from][to]);
        let whole = costs.costs.iter().all(|x| x.is_nan() || x.fract() == 0.0);
        let found = solved(&costs, whole, &case.name);
        let cheapest = cheapest_by_brute_force(&costs.costs, costs.cities);
        if whole {
            assert_eq!(found.cost, cheapest, "{}", case.name);
        } else {
            assert_close(found.cost, cheapest, &case.name);
        }
    });
}

/// The cost from one city to another, which may be random.
type CostOfPair<'a> = Box<dyn FnMut(&mut Random, usize, usize) -> f64 + 'a>;

/// Too large for brute force, but the prices prove that no assignment is cheaper.
#[test]
fn prices_prove_it_for_more_cities() {
    for cities in [2, 3, 12, 80, 200] {
        let mut random = Random(cities as u64);
        let mut shares = || -> Vec<f64> { (0..cities).map(|_| random.whole(1_000)).collect() };
        let (leaving, entering) = (shares(), shares());
        let cost = |name| -> CostOfPair<'_> {
            match name {
                "whole numbers" => Box::new(|random, _, _| random.whole(1_000)),
                "all equal" => Box::new(|_, _, _| 7.0),
                "all zero" => Box::new(|_, _, _| 0.0),
                "many ties" => Box::new(|random, _, _| random.whole(3)),
                // The cheapest arcs of every city lead to the same few.
                "the same few cheap" => {
                    Box::new(|random, _, to| 1e4 * (to as f64 / 9.0).floor() + random.whole(10))
                }
                "shares per city" => {
                    Box::new(|random, from, to| leaving[from] + entering[to] + random.whole(20))
                }
                // Only the way around is left.
                "one tour" => Box::new(move |random, from, to| {
                    if to == (from + 1) % cities {
                        random.whole(100)
                    } else {
                        1e9
                    }
                }),
                "hardly any connections" => Box::new(|random, _, _| {
                    if random.whole(20) == 0.0 {
                        random.whole(100)
                    } else {
                        1e9
                    }
                }),
                // Each city's cheapest arc leads to the next one, which has it even cheaper.
                "a long chain" => Box::new(|_, from, to| (from * to) as f64),
                "beyond 2^53" => Box::new(|random, _, _| random.up_to(1e18).round()),
                "fractional" => Box::new(|random, _, _| random.up_to(1.0)),
                "tiny" => Box::new(|random, _, _| random.up_to(1e-300)),
                "close to too large" => {
                    Box::new(move |random, _, _| random.up_to(1e307 / cities as f64))
                }
                _ => unreachable!(),
            }
        };
        for (name, whole) in [
            ("whole numbers", true),
            ("all equal", true),
            ("all zero", true),
            ("many ties", true),
            ("the same few cheap", true),
            ("shares per city", true),
            ("one tour", true),
            ("hardly any connections", true),
            ("a long chain", true),
            ("beyond 2^53", false),
            ("fractional", false),
            ("tiny", false),
            ("close to too large", false),
        ] {
            let (mut cost, mut random) = (cost(name), Random(cities as u64));
            let costs = matrix(cities, |from, to| cost(&mut random, from, to));
            solved(&costs, whole, &format!("{name}, {cities} cities"));
        }
    }
}

#[test]
fn stops_when_told_to() {
    let mut random = Random(1);
    let costs = matrix(1_500, |_, _| random.up_to(1.0));
    assert!(matches!(
        assignment(&costs, 1, &AtomicBool::new(true)),
        Err(Error::Stopped)
    ));
    // Short enough even for a release build.
    let stop = AtomicBool::new(false);
    thread::scope(|scope| {
        let call = scope.spawn(|| assignment(&costs, 1, &stop));
        thread::sleep(Duration::from_millis(3));
        stop.store(true, Ordering::Relaxed);
        assert!(matches!(call.join().unwrap(), Err(Error::Stopped)));
    });
}
