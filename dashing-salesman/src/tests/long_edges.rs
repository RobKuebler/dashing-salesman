use std::sync::atomic::AtomicBool;

use super::cases::Random as Coordinates;
use crate::candidates::Candidates;
use crate::costs::AnyCosts;
use crate::long_edges::LongEdges;
use crate::random::Random;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Instance, Metric};

/// 20 random places with 20 cities each, visited one after the other.
#[test]
fn chooses_one_long_edge_and_one_to_three_of_the_eight_closest() {
    let mut random = Coordinates(1);
    let xy: Vec<_> = (0..20)
        .flat_map(|_| {
            let [x, y] = [0; 2].map(|_| random.up_to(1e6));
            // With many cities in one place, the mean edge is short.
            [[x, y]; 20]
        })
        .collect();
    let (metric, endpoints) = (Metric::Euclidean, EndpointMode::RoundTrip);
    let instance = Instance::from_coordinates(xy.clone(), metric, endpoints).unwrap();
    let AnyCosts::Euclidean(costs) = &instance.costs else {
        unreachable!()
    };
    let stop = AtomicBool::new(false);
    let watch = &mut Watch::new(Limit::Kicks(0), &stop);
    let candidates = Candidates::new(costs, watch).unwrap().unwrap();
    let order: Vec<_> = (0..xy.len() as u32).collect();
    let long_edges = LongEdges::new(costs, &candidates, &order, None);
    // Two of the 20 places can be so close together that the edge between them is not long.
    let long = long_edges.list();
    assert!(long.len() > 12, "{}", long.len());

    let distance = |a: u32, b: u32| {
        let ([x1, y1], [x2, y2]) = (xy[a as usize], xy[b as usize]);
        (x1 - x2).hypot(y1 - y2)
    };
    let between = |[a, b]: [u32; 2], [c, d]: [u32; 2]| {
        let distances = [(a, c), (a, d), (b, c), (b, d)].map(|(a, b)| distance(a, b));
        distances.into_iter().fold(f64::INFINITY, f64::min)
    };
    let mut random = Random(1);
    let mut counts = [0; 5];
    for _ in 0..300 {
        let chosen = long_edges.choose(&mut random);
        counts[chosen.len()] += 1;
        for (i, edge) in chosen.iter().enumerate() {
            assert!(long.contains(edge) && !chosen[..i].contains(edge));
            let closer = |other: &&[u32; 2]| {
                **other != chosen[0] && between(chosen[0], **other) < between(chosen[0], *edge)
            };
            assert!(i == 0 || long.iter().filter(closer).count() < 8);
        }
    }
    assert_eq!(counts[..2], [0, 0]);
    assert!(counts[2..].iter().all(|&count| count > 50), "{counts:?}");
}
