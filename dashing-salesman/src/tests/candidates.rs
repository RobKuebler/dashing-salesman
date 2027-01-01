use std::sync::atomic::AtomicBool;

use super::cases::{Random, for_each_case};
use crate::EndpointMode;
use crate::asymmetric::{AveragedArcs, Ends, working_copy};
use crate::candidates::Candidates;
use crate::costs::{Coordinates, Costs, Matrix, Priced, Unrounded, with_costs};
use crate::path::{Path, with_round_trip};
use crate::watch::{Limit, Watch};

macro_rules! candidates {
    ($costs:expr) => {
        Candidates::new(
            $costs,
            &mut Watch::new(Limit::Kicks(0), &AtomicBool::new(false)),
        )
        .unwrap()
        .unwrap()
    };
}

/// City 0 has nine cities close to its right, and one far away in each other quadrant.
#[test]
fn coordinates_give_every_quadrant_its_nearest() {
    let mut xy = vec![[0.0, 0.0]];
    xy.extend((1..=9).map(|i| [i as f64, 1.0]));
    xy.extend([
        [-50.0, 1.0],
        [-60.0, -1.0],
        [70.0, -1.0],
        [-80.0, 1.0],
        [-90.0, 1.0],
    ]);
    let candidates = candidates!(&Coordinates::<Unrounded>::new(xy, 200.0));
    let cities: Vec<_> = candidates.of(0).iter().map(|&(_, city)| city).collect();
    // Two in the upper left, one each in the lower ones, and four in the upper right.
    assert_eq!(cities, [1, 2, 3, 4, 10, 11, 12, 13]);
}

/// The given cities come first, then those of the quadrants, nearest first. Costs may contain
/// prices, which change the order but not what counts as near.
#[test]
fn preferred_cities_come_before_the_nearest() {
    let mut xy = vec![[0.0, 0.0]];
    xy.extend((1..=9).map(|i| [i as f64, 1.0]));
    xy.extend([[-50.0, 1.0], [-60.0, -1.0], [70.0, -1.0]]);
    let costs = Coordinates::<Unrounded>::new(xy, 200.0);
    let mut prices = vec![0.0; 13];
    prices[12] = -100.0;
    let candidates = Candidates::starting_with(
        &Priced::new(&costs, prices),
        |city| {
            if city == 0 {
                vec![9, 8, 7, 6, 12]
            } else {
                vec![]
            }
        },
        &mut Watch::new(Limit::Kicks(0), &AtomicBool::new(false)),
    );
    let candidates = candidates.unwrap().unwrap();
    let cities: Vec<_> = candidates.of(0).iter().map(|&(_, city)| city).collect();
    assert_eq!(cities, [12, 1, 2, 6, 7, 8, 9, 10]);
    assert_eq!(candidates.of(0)[0].0, 70f64.hypot(1.0) - 100.0);
}

/// The nearest city of 0 is locked to it, and the second nearest one takes its place.
#[test]
fn the_locked_edge_is_no_candidate() {
    let mut xy = vec![[0.0, 0.0]];
    xy.extend((1..=20).map(|i| [i as f64, 0.5]));
    let costs = Coordinates::<Unrounded>::new(xy.clone(), 200.0);
    let matrix = Matrix::<true> {
        costs: (0..21 * 21).map(|i| costs.cost(i / 21, i % 21)).collect(),
        cities: 21,
        largest: 200.0,
    };
    let found = candidates!(&Path::between(&costs, 0, 1));
    let cities = |found: &Candidates| {
        found
            .of(0)
            .iter()
            .map(|&(_, city)| city)
            .collect::<Vec<_>>()
    };
    assert_eq!(cities(&found), [2, 3, 4, 5, 6, 7, 8, 9]);
    let found = candidates!(&Path::between(&matrix, 0, 1));
    assert_eq!(cities(&found), [2, 3, 4, 5, 6, 7, 8, 9]);
}

#[test]
fn what_the_locked_edge_costs_does_not_matter() {
    let mut random = Random(1);
    let mut costs = vec![0.0; 40 * 40];
    for a in 0..40 {
        for b in 0..a {
            let cost = random.up_to(100.0);
            (costs[a * 40 + b], costs[b * 40 + a]) = (cost, cost);
        }
    }
    for start in 0..39 {
        let end = start + 1;
        let rows = |cost| {
            let mut costs = costs.clone();
            (costs[start * 40 + end], costs[end * 40 + start]) = (cost, cost);
            let matrix = Matrix::<true> {
                costs,
                cities: 40,
                largest: 1e9,
            };
            let found = candidates!(&Path::between(&matrix, start, end));
            (0..40)
                .map(|city| found.of(city).to_vec())
                .collect::<Vec<_>>()
        };
        assert_eq!(rows(0.0), rows(1e9));
    }
}

/// Cities 3 and 7 each have only one other city close to them.
#[test]
fn the_dummy_city_leads_to_cities_that_are_hard_to_join_twice() {
    let mut x: Vec<_> = (0..20).map(f64::from).collect();
    (x[3], x[7]) = (-50.0, -51.0);
    let costs = x
        .iter()
        .flat_map(|a| x.iter().map(move |b| f64::abs(a - b)));
    let matrix = Matrix::<true> {
        costs: costs.collect(),
        cities: 20,
        largest: 70.0,
    };
    let found = candidates!(&Path::anywhere(&matrix));
    let best: Vec<_> = found.of(20).iter().map(|&(_, city)| city).collect();
    assert_eq!(best.len(), 8);
    assert!(best.contains(&3) && best.contains(&7), "{best:?}");
    let found = candidates!(&Path::from(&matrix, 3));
    let best: Vec<_> = found.of(20).iter().map(|&(_, city)| city).collect();
    assert!(!best.contains(&3) && best.contains(&7), "{best:?}");
}

/// The same with a dummy city for each end, which only asymmetric matrices have. What it costs to begin
/// or end in a city counts too: city 12 is not alone, but costs less than nothing as an end.
#[test]
fn two_dummy_cities_lead_to_the_best_ends_and_to_every_city() {
    let mut x: Vec<_> = (0..20).map(f64::from).collect();
    (x[3], x[7]) = (-50.0, -51.0);
    let costs = x
        .iter()
        .flat_map(|a| x.iter().map(move |b| f64::abs(a - b)));
    let original = Matrix::<false> {
        costs: costs.collect(),
        cities: 20,
        largest: 70.0,
    };
    let go = &AtomicBool::new(false);
    let ends = Ends::new(&original, EndpointMode::FreeEnds).told_apart();
    let mut matrix = working_copy(&original, &ends, Vec::new(), 1, go).unwrap();
    for dummy in [20, 21] {
        (matrix.costs[dummy * 22 + 12], matrix.costs[12 * 22 + dummy]) = (-20.0, -20.0);
    }
    let found = candidates!(&AveragedArcs::<true>::new(matrix, ends, 1, go).unwrap());
    let cities = |city| -> Vec<_> { found.of(city).iter().map(|&(_, other)| other).collect() };
    for dummy in [20, 21] {
        let best = cities(dummy);
        assert_eq!(best.len(), 8);
        // Not the other dummy city, because the edge between them is locked.
        assert!(best.iter().all(|&city| city < 20), "{best:?}");
        assert!(
            [3, 7, 12].iter().all(|city| best.contains(city)),
            "{best:?}"
        );
    }
    for city in 0..20 {
        let near = cities(city);
        assert!(near.contains(&20) && near.contains(&21), "{city}: {near:?}");
    }
}

/// City 0 has two groups of cities around it. The near one hides the far one from a plain look at
/// the cheapest.
#[test]
fn a_matrix_gives_spread_out_candidates() {
    let mut x = vec![0.0];
    x.extend((0..10).map(|i| 10.0 + i as f64));
    x.extend((0..10).map(|i| -30.0 - i as f64));
    let costs = x
        .iter()
        .flat_map(|a| x.iter().map(move |b| f64::abs(a - b)));
    let matrix = Matrix::<true> {
        costs: costs.collect(),
        cities: 21,
        largest: 49.0,
    };
    let candidates = candidates!(&matrix);
    let cities: Vec<_> = candidates.of(0).iter().map(|&(_, city)| city).collect();
    assert_eq!(cities, [1, 2, 3, 4, 5, 6, 7, 11]);
}

#[test]
fn every_city_has_8_different_candidates_or_all_others() {
    let test = |case: &super::cases::Case| {
        let real = case.costs.len();
        // Shorter paths are never searched.
        if !case.symmetric() || case.endpoints != EndpointMode::RoundTrip && real < 6 {
            return;
        }
        let (candidates, dummy, locked) = with_costs!(&case.instance.costs, costs => {
            with_round_trip!(costs, case.endpoints, tour, _open => {
                (candidates!(tour), tour.dummy_city(), tour.locked_edge())
            })
        });
        let cities = real + usize::from(dummy.is_some());
        let others = cities - 1 - usize::from(locked.is_some());
        for city in 0..cities {
            let found = candidates.of(city as u32);
            assert_eq!(found.len(), 8.min(others), "{}", case.name);
            assert!(found.is_sorted_by(|a, b| a.0 <= b.0), "{}", case.name);
            for (i, &(cost, other)) in found.iter().enumerate() {
                let other = other as usize;
                let at_dummy = [city, other].contains(&real);
                let expected = if at_dummy {
                    0.0
                } else {
                    case.costs[city][other]
                };
                assert_eq!(cost, expected, "{}", case.name);
                assert_ne!(city, other, "{}", case.name);
                assert!(found[..i].iter().all(|earlier| earlier.1 as usize != other));
                let is_locked =
                    |[a, b]: [usize; 2]| (a, b) == (city, other) || (b, a) == (city, other);
                assert!(!locked.is_some_and(is_locked), "{}", case.name);
            }
            let has_dummy = found.iter().any(|&(_, other)| other as usize == real);
            let expected = city != real && locked.is_none_or(|[a, b]| (a, b) != (real, city));
            assert_eq!(has_dummy, expected && dummy.is_some(), "{}", case.name);
        }
    };
    for_each_case(2..=12, test);
    for_each_case(40..=40, test);
}
