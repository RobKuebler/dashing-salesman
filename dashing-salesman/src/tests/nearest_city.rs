use std::sync::atomic::AtomicBool;

use super::cases::{Case, for_each_case};
use crate::{EndpointMode, Error, InitialCity, Instance};

fn run(case: &Case, initial_city: InitialCity) -> Result<crate::Trip, Error> {
    case.instance
        .nearest_city(initial_city, &AtomicBool::new(false))
}

/// The textbook rule, as in the user's notebook `nearest_city`. A fixed end comes last.
fn reference(case: &Case, first: usize) -> Vec<usize> {
    let end = match case.endpoints {
        EndpointMode::FixedStartAndEnd { end, .. } if end != first => Some(end),
        _ => None,
    };
    let mut order = vec![first];
    let mut outside: Vec<usize> = (0..case.costs.len())
        .filter(|&city| city != first && Some(city) != end)
        .collect();
    while !outside.is_empty() {
        let from = order[order.len() - 1];
        let nearest = (0..outside.len())
            .min_by(|&a, &b| case.costs[from][outside[a]].total_cmp(&case.costs[from][outside[b]]))
            .unwrap();
        order.push(outside.remove(nearest));
    }
    order.extend(end);
    order
}

#[test]
fn follows_the_rule_from_every_initial_city() {
    for_each_case(1..=7, check);
    for_each_case(30..=30, check);
}

fn check(case: &Case) {
    let cities = case.costs.len();
    let expected = |first| case.instance.trip(reference(case, first));
    let fixed = match case.endpoints {
        EndpointMode::FixedStart { start } | EndpointMode::FixedStartAndEnd { start, .. } => {
            Some(start)
        }
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => None,
    };

    let trip = run(case, InitialCity::First).unwrap();
    case.check(&trip);
    assert_eq!(trip, expected(fixed.unwrap_or(0)), "{}", case.name);

    if fixed.is_some() {
        for initial_city in [InitialCity::City(0), InitialCity::All] {
            assert_eq!(
                run(case, initial_city).unwrap_err().to_string(),
                "initial_city cannot be passed when the start is fixed, because building begins there",
                "{}",
                case.name
            );
        }
        return;
    }
    for city in 0..cities {
        let trip = run(case, InitialCity::City(city)).unwrap();
        assert_eq!(trip, expected(city), "{}, from {city}", case.name);
    }
    let best = (0..cities)
        .map(expected)
        .min_by(|a, b| a.cost.total_cmp(&b.cost))
        .unwrap();
    assert_eq!(run(case, InitialCity::All).unwrap(), best, "{}", case.name);
}

#[test]
fn rejects_an_initial_city_that_does_not_exist() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    let result = instance.nearest_city(InitialCity::City(3), &AtomicBool::new(false));
    assert_eq!(
        result.unwrap_err().to_string(),
        "initial_city is 3, but the cities are numbered 0 to 2"
    );
}

#[test]
fn stops_when_told_to() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    let result = instance.nearest_city(InitialCity::All, &AtomicBool::new(true));
    assert_eq!(result, Err(Error::Stopped));
}
