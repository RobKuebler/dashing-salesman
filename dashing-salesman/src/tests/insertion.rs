use std::sync::atomic::AtomicBool;

use super::cases::{Case, for_each_case};
use crate::{EndpointMode, Error, InitialCity, Instance, Trip};

/// Both insertion rules by brute force: at every step, each outside city is tried at each
/// position. On symmetric round trips this is the user's notebook functions `greedy_insert`
/// (`k` is `None`) and `regretful_insert`, corrected to break equal regrets by the cheapest
/// insertion and then the lowest number.
fn reference(case: &Case, first: usize, k: Option<usize>) -> Vec<usize> {
    let mut order = vec![first];
    if let EndpointMode::FixedStartAndEnd { end, .. } = case.endpoints {
        if end != first {
            order.push(end);
        }
    }
    let mut outside: Vec<usize> = (0..case.costs.len())
        .filter(|city| !order.contains(city))
        .collect();
    while !outside.is_empty() {
        let len = order.len();
        // The indices at which a city may go. A round trip's last one is its way back.
        let positions = match case.endpoints {
            EndpointMode::RoundTrip | EndpointMode::FixedStart { .. } => 1..len + 1,
            EndpointMode::FixedStartAndEnd { .. } => 1..len,
            EndpointMode::FreeEnds => 0..len + 1,
        };
        // (regret, increase, city, position) of the city to insert.
        let mut chosen: Option<(f64, f64, usize, usize)> = None;
        for &city in &outside {
            let mut increases: Vec<(f64, usize)> = positions
                .clone()
                .map(|position| {
                    let before = (position + len - 1) % len;
                    let cyclic = case.endpoints == EndpointMode::RoundTrip;
                    let before = (cyclic || position > 0).then(|| order[before]);
                    let after = (cyclic || position < len).then(|| order[position % len]);
                    let cost = |a: Option<usize>, b: Option<usize>| match (a, b) {
                        (Some(a), Some(b)) if a != b => case.costs[a][b],
                        _ => 0.0,
                    };
                    let increase =
                        cost(before, Some(city)) + cost(Some(city), after) - cost(before, after);
                    (increase, position)
                })
                .collect();
            // Stable, so the first position wins among equals.
            increases.sort_by(|a, b| a.0.total_cmp(&b.0));
            let (increase, position) = increases[0];
            let regret = match k {
                Some(k) if increases.len() >= k => increases[k - 1].0 - increase,
                _ => 0.0,
            };
            if chosen.is_none_or(|(most, cheapest, ..)| {
                regret > most || (regret == most && increase < cheapest)
            }) {
                chosen = Some((regret, increase, city, position));
            }
        }
        let (.., city, position) = chosen.unwrap();
        order.insert(position, city);
        outside.retain(|&other| other != city);
    }
    order
}

fn run(case: &Case, k: Option<usize>, initial_city: InitialCity) -> Result<Trip, Error> {
    let stop = AtomicBool::new(false);
    match k {
        None => case.instance.cheapest_insertion(initial_city, &stop),
        Some(k) => case.instance.regret_insertion(k, initial_city, &stop),
    }
}

fn check(case: &Case, k: Option<usize>) {
    let name = format!("{}, k {k:?}", case.name);
    let cities = case.costs.len();
    let expected = |first| case.instance.trip(reference(case, first, k));
    let fixed = match case.endpoints {
        EndpointMode::FixedStart { start } | EndpointMode::FixedStartAndEnd { start, .. } => {
            Some(start)
        }
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => None,
    };

    let trip = run(case, k, InitialCity::First).unwrap();
    case.check(&trip);
    assert_eq!(trip, expected(fixed.unwrap_or(0)), "{name}");

    if fixed.is_some() {
        assert!(run(case, k, InitialCity::City(0)).is_err(), "{name}");
        assert!(run(case, k, InitialCity::All).is_err(), "{name}");
        return;
    }
    for city in 0..cities {
        let trip = run(case, k, InitialCity::City(city)).unwrap();
        assert_eq!(trip, expected(city), "{name}, from {city}");
    }
    let best = (0..cities)
        .map(expected)
        .min_by(|a, b| a.cost.total_cmp(&b.cost))
        .unwrap();
    assert_eq!(run(case, k, InitialCity::All).unwrap(), best, "{name}");
}

#[test]
fn cheapest_insertion_follows_the_rule() {
    for_each_case(1..=7, |case| check(case, None));
    for_each_case(20..=20, |case| check(case, None));
}

#[test]
fn regret_insertion_follows_the_rule() {
    for_each_case(1..=7, |case| {
        for k in [2, 3, 100] {
            check(case, Some(k));
        }
    });
    for_each_case(20..=20, |case| {
        for k in [2, 4] {
            check(case, Some(k));
        }
    });
}

#[test]
fn rejects_k_below_2() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    for k in [0, 1] {
        let result = instance.regret_insertion(k, InitialCity::First, &AtomicBool::new(false));
        assert_eq!(
            result.unwrap_err().to_string(),
            format!("k is {k}, but must be at least 2")
        );
    }
}

#[test]
fn stops_when_told_to() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    let stop = AtomicBool::new(true);
    let cheapest = instance.cheapest_insertion(InitialCity::First, &stop);
    let regret = instance.regret_insertion(2, InitialCity::First, &stop);
    assert_eq!(cheapest, Err(Error::Stopped));
    assert_eq!(regret, Err(Error::Stopped));
}
