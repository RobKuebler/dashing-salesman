use std::sync::atomic::AtomicBool;

use super::cases::for_each_case;
use crate::EndpointMode;
use crate::candidates::Candidates;
use crate::costs::{Coordinates, Matrix, Unrounded, with_costs};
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
        if case.endpoints != EndpointMode::RoundTrip || !case.symmetric() {
            return;
        }
        let candidates = with_costs!(&case.instance.costs, costs => candidates!(costs));
        for city in 0..case.costs.len() {
            let found = candidates.of(city as u32);
            assert_eq!(found.len(), 8.min(case.costs.len() - 1), "{}", case.name);
            assert!(found.is_sorted_by(|a, b| a.0 <= b.0), "{}", case.name);
            for (i, &(cost, other)) in found.iter().enumerate() {
                assert_eq!(cost, case.costs[city][other as usize], "{}", case.name);
                assert!(found[..i].iter().all(|earlier| earlier.1 != other));
            }
        }
    };
    for_each_case(2..=12, test);
    for_each_case(40..=40, test);
}
