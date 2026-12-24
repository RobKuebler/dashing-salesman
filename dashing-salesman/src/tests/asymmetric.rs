//! Asymmetric round trips too large for dynamic programming. `tests/search.rs` checks the search step
//! by step.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::cases::{Case, Random, for_each_case};
use crate::asymmetric::{GuidingPrices, PricedArcs};
use crate::candidates::Candidates;
use crate::city_prices::SparseGraph;
use crate::costs::{AnyCosts, Matrix};
use crate::search::Search;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error, random};

static GO: AtomicBool = AtomicBool::new(false);

const KINDS: [&str; 5] = [
    "random costs",
    "distances with a share per city",
    "clusters",
    "few connections",
    "hardly any connections",
];

/// A round trip with costs of one of the [`KINDS`]. `cities` must be a multiple of 20.
fn case(kind: &str, cities: usize, seed: u64) -> Case {
    let mut random = Random(seed);
    let place = |random: &mut Random| [0; 2].map(|_| random.up_to(1e3));
    let centers: Vec<_> = (0..cities / 20).map(|_| place(&mut random)).collect();
    let cluster = |city: usize| city % centers.len();
    let xy: Vec<_> = (0..cities).map(|_| place(&mut random)).collect();
    let shares: Vec<_> = (0..cities).map(|_| random.up_to(1e5)).collect();
    let distance = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).hypot(a[1] - b[1]);
    let mut cost = |from: usize, to: usize| {
        let uneven = 1.0 + random.up_to(0.5);
        let within = uneven * distance(xy[from], xy[to]);
        let [a, b] = [from, to].map(cluster);
        match kind {
            "random costs" => random.up_to(1e3),
            "distances with a share per city" => within + shares[to],
            "clusters" => within + 1e3 * uneven * distance(centers[a], centers[b]),
            // Always one way around, and a few more per city.
            _ => {
                let more = if kind == "few connections" { 5.0 } else { 2.0 };
                if from == (to + 1) % cities || random.whole(cities) < more {
                    random.up_to(1e3)
                } else {
                    1e9
                }
            }
        }
    };
    let row = |from| {
        (0..cities)
            .map(|to| if from == to { f64::NAN } else { cost(from, to) })
            .collect()
    };
    let costs = (0..cities).map(row).collect();
    let name = format!("{kind}, {cities} cities, seed {seed}");
    Case::from_matrix(name, costs, EndpointMode::RoundTrip)
}

fn matrix(case: &Case) -> &Matrix<false> {
    let AnyCosts::Asymmetric(matrix) = &case.instance.costs else {
        unreachable!("{} is asymmetric", case.name)
    };
    matrix
}

/// No tour can beat the lower bound, so the excess is at most the gap.
///
/// The limits are about twice the largest gap when this was written. Clusters can trap the search in a
/// wrong route between them. With hardly any connections, it does not always find a tour without a
/// missing one, so any valid tour will do for them.
#[test]
fn comes_close_to_the_lower_bound() {
    for (kind, limit) in KINDS.into_iter().zip([2.0, 0.01, 3.0, 0.7, f64::INFINITY]) {
        for seed in 0..3 {
            let case = case(kind, 200, seed);
            let trip = case.instance.search(Limit::Kicks(3_000), 1, None, &GO);
            let trip = trip.unwrap();
            case.check(&trip);
            let bound = case.instance.lower_bound(&GO).unwrap();
            let gap = 100.0 * (trip.cost / bound - 1.0);
            assert!(gap < limit, "{}: {gap}%", case.name);
        }
    }
}

/// The value of the 1-tree over all arcs.
fn tree_value(costs: &Matrix<false>, prices: &[f64]) -> f64 {
    let graph = SparseGraph::closed_for(EndpointMode::RoundTrip, costs.cities);
    let mut graph = graph.with_directions();
    for (a, b) in (0..costs.cities).flat_map(|a| (0..costs.cities).map(move |b| (a, b))) {
        if a != b {
            graph.add(costs, a, b);
        }
    }
    graph.cheapest_tree(prices).value
}

/// The price rounds only know a few arcs. If they trusted those, the tree over all arcs would get up
/// to 2.4% worse on these instances.
#[test]
fn price_rounds_never_make_the_prices_worse() {
    let test = |case: &Case| {
        let costs = matrix(case);
        let first = GuidingPrices::of_assignment(costs, &GO).unwrap();
        let before = tree_value(costs, &first.prices);
        let tour = case.instance.greedy_edge_matching(&GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let (improved, _) = first.improved(costs, &mut watch).unwrap();
        let after = tree_value(costs, &improved.prices);
        let rounding = 1e-12 * costs.largest * costs.cities as f64;
        assert!(
            after >= before - rounding,
            "{}: {before} to {after}",
            case.name
        );
        assert!(after <= tour.cost + rounding, "{}: {after}", case.name);
    };
    for kind in KINDS {
        for seed in 0..5 {
            test(&case(kind, 200, seed));
        }
    }
    for_each_case(3..=12, |case| {
        if !case.symmetric() && case.endpoints == EndpointMode::RoundTrip {
            test(case);
        }
    });
}

#[test]
fn finishes_the_setup_if_there_is_no_time() {
    for kind in KINDS {
        let case = case(kind, 100, 0);
        for budget in [0, 1, 10].map(Duration::from_millis) {
            case.check(&case.instance.solve(budget, 0, None, &GO).unwrap());
        }
    }
}

/// The temperature goes by how much dearer the fifth candidate is than the first. That fails if most
/// cities have to use missing connections for it. A tree that costs nothing must not matter: with
/// prices, its cost is a tiny number instead of 0.
#[test]
fn the_unit_of_the_temperature_fits_the_costs() {
    let unit = |costs: &Matrix<false>| {
        let prices = GuidingPrices::of_assignment(costs, &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        prices.improved(costs, &mut watch).unwrap().1
    };
    for seed in 0..20 {
        let few = unit(matrix(&case("hardly any connections", 60, seed)));
        assert!((1.0..1e3).contains(&few), "seed {seed}: {few}");

        let mut random = Random(seed);
        let costs = (0..60 * 60).map(|_| (random.whole(60) - 5.0).clamp(0.0, 9.0));
        let costs = Matrix {
            costs: costs.collect(),
            cities: 60,
            largest: 9.0,
        };
        let free = unit(&costs);
        assert!((0.01..9.0).contains(&free), "seed {seed}: {free}");
    }
}

/// Two neighbouring stretches with at most 50 cities together change places.
#[test]
fn kicks_stay_local() {
    let case = case("random costs", 200, 0);
    let costs = matrix(&case);
    let prices = GuidingPrices::of_assignment(costs, &GO).unwrap();
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let costs = PricedArcs::new(costs.clone(), prices.prices, 1.0, &GO).unwrap();
    let mut search = Search::new(&costs, &candidates, (0..200).collect());
    while search.next_in_queue().is_some() {}
    let mut random = random::Random(1);
    let mut most = 0;
    for _ in 0..2_000 {
        search.kick(&mut random);
        while search.next_in_queue().is_some() {}
        let order: Vec<_> = search.tour().collect();
        let steps = |place: usize| (order[(place + 1) % 200] + 200 - order[place]) % 200;
        let cuts: Vec<_> = (0..200).filter(|&place| steps(place) != 1).collect();
        assert_eq!(cuts.len(), 3);
        // The longest stretch is the one that stays.
        let stretches = [
            cuts[1] - cuts[0],
            cuts[2] - cuts[1],
            cuts[0] + 200 - cuts[2],
        ];
        most = most.max(200 - stretches.into_iter().max().unwrap());
        search.undo();
    }
    assert_eq!(most, 50);
}

/// If anything costs more, the total may overflow, and the instance is rejected.
#[test]
fn copes_with_the_largest_costs() {
    let largest = f64::MAX / 20.001;
    let mut random = Random(1);
    let few = (0..400).map(|_| {
        if random.whole(3) == 0.0 {
            largest
        } else {
            random.up_to(1.0)
        }
    });
    let few: Vec<_> = few.collect();
    let many = (0..400).map(|_| random.up_to(largest)).collect();
    for costs in [few, many] {
        let costs: Vec<_> = costs.chunks(20).map(|row| row.to_vec()).collect();
        let case = Case::from_matrix("large".into(), costs, EndpointMode::RoundTrip);
        case.check(
            &case
                .instance
                .search(Limit::Kicks(100), 0, None, &GO)
                .unwrap(),
        );
    }
}

#[test]
fn stops_during_setup_and_search() {
    let case = case("random costs", 1_000, 0);
    for wait in [0, 100, 1_000, 3_000].map(Duration::from_millis) {
        let stop = AtomicBool::new(false);
        let result = thread::scope(|scope| {
            let search = scope.spawn(|| case.instance.solve(Duration::MAX, 0, None, &stop));
            thread::sleep(wait);
            stop.store(true, Ordering::Relaxed);
            search.join().unwrap()
        });
        assert_eq!(result, Err(Error::Stopped));
    }
}
