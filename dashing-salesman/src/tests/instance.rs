use super::cases::for_each_case;
use crate::{EndpointMode, Error, Instance, Metric};

const ROUND_TRIP: EndpointMode = EndpointMode::RoundTrip;

fn message(instance: Result<Instance, Error>) -> String {
    instance.expect_err("the input is wrong").to_string()
}

#[test]
fn detects_symmetry() {
    for_each_case(1..=4, |case| {
        assert_eq!(case.instance.symmetric(), case.symmetric(), "{}", case.name);
    });
}

#[test]
fn costs_are_equal_within_a_relative_1e_12() {
    let symmetric = |there: f64, back: f64| {
        Instance::from_matrix(vec![0.0, there, back, 0.0], ROUND_TRIP)
            .unwrap()
            .symmetric()
    };
    assert!(symmetric(1e6, 1e6 + 0.5e-6));
    assert!(!symmetric(1e6, 1e6 + 2e-6));
    assert!(!symmetric(0.0, 1e-300));
}

#[test]
fn rejects_coordinates_that_are_not_finite() {
    let create = |xy| {
        message(Instance::from_coordinates(
            xy,
            Metric::Euclidean,
            ROUND_TRIP,
        ))
    };
    assert_eq!(
        create(vec![[0.0, 1.0], [f64::NAN, 1.0]]),
        "x of city 1 is NaN"
    );
    assert_eq!(
        create(vec![[0.0, f64::NEG_INFINITY]]),
        "y of city 0 is -inf"
    );
}

#[test]
fn rejects_wrong_costs() {
    let create = |cost| {
        let mut costs = vec![1.0; 9];
        costs[5] = cost;
        message(Instance::from_matrix(costs, ROUND_TRIP))
    };
    assert_eq!(create(f64::NAN), "cost from city 1 to city 2 is NaN");
    assert_eq!(
        create(f64::INFINITY),
        "cost from city 1 to city 2 is inf. For a missing connection, enter a large finite cost"
    );
    assert_eq!(
        create(-0.5),
        "cost from city 1 to city 2 is -0.5, but costs must not be negative"
    );
}

#[test]
fn rejects_totals_that_overflow() {
    let largest = 1.7e308;
    let matrix = message(Instance::from_matrix(vec![largest; 4], ROUND_TRIP));
    assert!(
        matrix.starts_with("cost from city 0 to city 1 is 17")
            && matrix.ends_with(", so large that a tour's total would overflow"),
        "{matrix}"
    );
    for far in [1e200, largest] {
        let xy = vec![[-far, 0.0], [far, 0.0]];
        assert_eq!(
            message(Instance::from_coordinates(xy, Metric::Rounded, ROUND_TRIP)),
            "the cities are so far apart that a tour's total would overflow"
        );
    }
}

#[test]
fn rejects_wrong_numbers_of_cities() {
    let none = "an instance needs at least 1 city, but there are 0";
    assert_eq!(message(Instance::from_matrix(vec![], ROUND_TRIP)), none);
    assert_eq!(
        message(Instance::from_coordinates(
            vec![],
            Metric::Euclidean,
            ROUND_TRIP
        )),
        none
    );
    assert_eq!(
        message(Instance::from_matrix(vec![1.0; 12], ROUND_TRIP)),
        "the matrix has 12 costs, which does not make a square"
    );
}

#[test]
fn rejects_wrong_ends() {
    let create = |endpoints| Instance::from_matrix(vec![1.0; 9], endpoints);
    assert_eq!(
        message(create(EndpointMode::FixedStart { start: 3 })),
        "start is 3, but the cities are numbered 0 to 2"
    );
    assert_eq!(
        message(create(EndpointMode::FixedStartAndEnd { start: 0, end: 9 })),
        "end is 9, but the cities are numbered 0 to 2"
    );
    assert_eq!(
        message(create(EndpointMode::FixedStartAndEnd { start: 2, end: 2 })),
        "start and end are both 2, but must differ in a path with 2 or more cities"
    );
}
