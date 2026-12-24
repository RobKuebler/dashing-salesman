use std::sync::atomic::AtomicBool;

use super::cases::{Case, for_each_case, for_each_permutation};
use crate::{EndpointMode, Error, Instance, Metric, Trip};

fn greedy_edge_matching(instance: &Instance) -> Trip {
    instance
        .greedy_edge_matching(&AtomicBool::new(false))
        .unwrap()
}

/// The edges of `order`. Without a direction, each one begins at its lower-numbered city.
fn edges(case: &Case, order: &[usize]) -> Vec<(usize, usize)> {
    let mut edges: Vec<_> = order.windows(2).map(|pair| (pair[0], pair[1])).collect();
    if case.endpoints == EndpointMode::RoundTrip && order.len() > 1 {
        edges.push((order[order.len() - 1], order[0]));
    }
    if case.symmetric() {
        for edge in &mut edges {
            *edge = (edge.0.min(edge.1), edge.0.max(edge.1));
        }
    }
    edges
}

/// The rule itself: an edge fits as long as some order with the right ends contains it and all
/// edges taken so far. Where costs tie, any of the cheapest edges is right.
#[test]
fn always_takes_the_cheapest_edge_that_still_fits() {
    for_each_case(1..=6, |case| {
        let trip = greedy_edge_matching(&case.instance);
        case.check(&trip);

        let mut orders = Vec::new();
        for_each_permutation(&mut (0..case.costs.len()).collect(), 0, &mut |order| {
            if case.has_right_ends(order) {
                orders.push(edges(case, order));
            }
        });
        let cost = |&(from, to): &(usize, usize)| case.costs[from][to];
        let mut taken = edges(case, &trip.order);
        taken.sort_by(|a, b| cost(a).total_cmp(&cost(b)));
        for (i, edge) in taken.iter().enumerate() {
            let cheapest = orders
                .iter()
                .flatten()
                .filter(|edge| !taken[..i].contains(edge))
                .map(cost)
                .fold(f64::INFINITY, f64::min);
            assert!(
                cost(edge) <= cheapest,
                "{}: {:?} takes {edge:?} although an edge for {cheapest} fits",
                case.name,
                trip.order
            );
            orders.retain(|order| order.contains(edge));
        }
    });
}

/// The same for instances with too many orders to try. An edge that was not taken must not fit
/// next to the edges of the trip that cost at most as much: one of its cities has no free side
/// left, both are in the same piece, or it joins the pieces of the two fixed ends.
#[test]
fn leaves_out_no_cheaper_edge_on_larger_instances() {
    for_each_case(60..=60, |case| {
        let trip = greedy_edge_matching(&case.instance);
        case.check(&trip);

        let order = &trip.order;
        let last = order.len() - 1;
        let symmetric = case.symmetric();
        let round_trip = case.endpoints == EndpointMode::RoundTrip;
        let fixed_ends = matches!(case.endpoints, EndpointMode::FixedStartAndEnd { .. });
        // What the edge after each place costs, and the one before it. At the ends of a path there
        // is none: the side stays free, which is like an endless cost, or it is fixed.
        let mut after: Vec<_> = (0..last)
            .map(|i| case.costs[order[i]][order[i + 1]])
            .collect();
        let (first_before, last_after) = match case.endpoints {
            EndpointMode::RoundTrip => {
                let closing = case.costs[order[last]][order[0]];
                (closing, closing)
            }
            EndpointMode::FixedStartAndEnd { .. } => (0.0, 0.0),
            EndpointMode::FixedStart { .. } => (0.0, f64::INFINITY),
            EndpointMode::FreeEnds => (f64::INFINITY, f64::INFINITY),
        };
        after.push(last_after);
        let before = |i: usize| if i == 0 { first_before } else { after[i - 1] };

        for a in 0..=last {
            for b in (0..=last).filter(|&b| b != a) {
                let cost = case.costs[order[a]][order[b]];
                let taken = |i: usize| after[i] <= cost;
                let mut full = after[a] <= cost || before(b) <= cost;
                if symmetric {
                    full = [a, b].iter().any(|&i| after[i].max(before(i)) <= cost);
                }
                let (low, high) = (a.min(b), a.max(b));
                let between = (low..high).all(taken);
                let outside = (0..low).chain(high..last).all(taken);
                let same_piece = between || (round_trip && outside && last_after <= cost);
                assert!(
                    full || same_piece || (fixed_ends && outside),
                    "{}: {order:?} leaves out {} to {}",
                    case.name,
                    order[a],
                    order[b]
                );
            }
        }
    });
}

/// Without ties there is only one right result.
#[test]
fn coordinates_and_their_matrix_give_the_same_trip() {
    for_each_case(150..=150, |case| {
        if !case.name.starts_with("anywhere, Euclidean") {
            return;
        }
        let matrix = Case::from_matrix(case.name.clone(), case.costs.clone(), case.endpoints);
        assert_eq!(
            greedy_edge_matching(&case.instance),
            greedy_edge_matching(&matrix.instance),
            "{}",
            case.name
        );
    });
}

/// The two cheapest edges, 0 to 1 and 1 to 2, would leave city 3 out if both ends were fixed.
#[test]
fn never_joins_the_fixed_ends_too_early() {
    let xy = vec![[0.0, 0.0], [1.0, 0.0], [2.5, 0.0], [9.0, 0.0]];
    for (endpoints, expected) in [
        (EndpointMode::FreeEnds, [0, 1, 2, 3]),
        (
            EndpointMode::FixedStartAndEnd { start: 0, end: 2 },
            [0, 1, 3, 2],
        ),
        (
            EndpointMode::FixedStartAndEnd { start: 1, end: 0 },
            [1, 2, 3, 0],
        ),
        (EndpointMode::FixedStart { start: 1 }, [1, 0, 2, 3]),
    ] {
        let instance = Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints);
        let trip = greedy_edge_matching(&instance.unwrap());
        assert_eq!(trip.order, expected, "{endpoints:?}");
    }
}

/// This would take minutes if every city looked at the same few cities again and again.
#[test]
fn many_cities_in_one_place_are_no_problem() {
    let xy = vec![[1.0, 2.0]; 20_000];
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
    assert_eq!(greedy_edge_matching(&instance.unwrap()).cost, 0.0);
}

#[test]
fn stops_when_told_to() {
    let instance = Instance::from_matrix(vec![1.0; 9], EndpointMode::RoundTrip).unwrap();
    let stopped = instance.greedy_edge_matching(&AtomicBool::new(true));
    assert_eq!(stopped, Err(Error::Stopped));
}

#[test]
fn negative_zero_is_as_cheap_as_zero() {
    let mut costs = vec![5.0; 16];
    for (a, b) in [(0, 2), (2, 1), (1, 3)] {
        costs[a * 4 + b] = -0.0;
        costs[b * 4 + a] = -0.0;
    }
    let instance = Instance::from_matrix(costs, EndpointMode::FreeEnds).unwrap();
    assert_eq!(greedy_edge_matching(&instance).order, [0, 2, 1, 3]);
}
