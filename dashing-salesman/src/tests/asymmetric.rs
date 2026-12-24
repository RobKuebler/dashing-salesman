//! Asymmetric round trips too large for dynamic programming. `tests/search.rs` checks the search step
//! by step.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use super::cases::{Case, Random, for_each_case};
use super::tour::random_exchange;
use crate::asymmetric::{AveragedArcs, Choice, GuidingPrices, PricedArcs, working_copy};
use crate::candidates::Candidates;
use crate::city_prices::SparseGraph;
use crate::costs::{AnyCosts, Matrix};
use crate::search::Search;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error, Instance, random};

static GO: AtomicBool = AtomicBool::new(false);

const KINDS: [&str; 7] = [
    "random costs",
    "distances with a service time",
    "nearly symmetric",
    "distances with a share per city",
    "clusters",
    "few connections",
    "hardly any connections",
];

/// A round trip with costs of one of the [`KINDS`].
fn case(kind: &str, cities: usize, seed: u64) -> Case {
    let mut random = Random(seed);
    let place = |random: &mut Random| [0; 2].map(|_| random.up_to(1e3));
    let centers: Vec<_> = (0..cities.div_ceil(20))
        .map(|_| place(&mut random))
        .collect();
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
            "distances with a service time" => distance(xy[from], xy[to]) + shares[to],
            "nearly symmetric" => (0.9 + 0.2 * uneven) * distance(xy[from], xy[to]),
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
/// The limits are about twice the largest gap when this was written. With hardly any connections, the
/// search does not always find a tour without a missing one, so any valid tour will do for them.
///
/// Clusters get more seeds. They trap the search without reversals in a wrong route between them: alone,
/// it made half of these tours 3 to 30% too long. Which ones depended on the last bits of the prices,
/// and so on the maths library of the system.
#[test]
fn comes_close_to_the_lower_bound() {
    for (kind, limit) in KINDS
        .into_iter()
        .zip([2.0, 0.01, 2.0, 0.01, 3.0, 0.7, f64::INFINITY])
    {
        for seed in 0..if kind == "clusters" { 10 } else { 3 } {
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

/// `rarely_misses_the_optimum_of_small_instances` draws both directions apart from each other, so it
/// hardly ever gets costs that are nearly symmetric.
#[test]
fn rarely_misses_the_optimum_of_nearly_symmetric_instances() {
    for (kind, kicks) in [
        ("distances with a service time", 20),
        ("nearly symmetric", 300),
    ] {
        let mut missed = 0;
        for cities in 5..=14 {
            for seed in 0..20 {
                let case = case(kind, cities, seed);
                // Up to 14 cities, this is dynamic programming.
                let optimum = case.instance.solve(Duration::ZERO, 0, None, &GO).unwrap();
                let trip = case.instance.search(Limit::Kicks(kicks), 1, None, &GO);
                let excess = trip.unwrap().cost - optimum.cost;
                assert!(excess <= 0.05 * optimum.cost, "{}: {excess}", case.name);
                missed += usize::from(excess > 1e-7 * optimum.cost);
            }
        }
        assert!(missed <= 2, "{kind}: missed {missed} of 200");
    }
}

/// If the search expected too little from a move, it would only find worse tours, and nothing else would
/// fail.
#[test]
fn knows_what_a_reversal_changes_before_making_it() {
    let mut random = Random(1);
    for cities in [20, 300] {
        let case = case("random costs", cities, 0);
        let costs = AveragedArcs::new(working_copy(matrix(&case), Vec::new()), &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let candidates = Candidates::new(&costs, &mut watch).unwrap().unwrap();
        let mut search = Search::new(&costs, &candidates, (0..cities).collect());
        // How much the two directions of the tour differ from their mean.
        let skew = |search: &Search<AveragedArcs>| {
            let mut order: Vec<_> = search.tour().map(|city| city as usize).collect();
            let there = case.cost(&order);
            order.reverse();
            (there - case.cost(&order)).abs() / 2.0
        };
        let mut moves = 0;
        while moves < 500 {
            let (exchange, ..) = random_exchange(&mut random, cities);
            if !exchange.makes_one_tour() {
                continue;
            }
            let (before, gain) = (skew(&search), search.gain_from_skews(&exchange));
            search.apply(&exchange);
            let after = skew(&search);
            assert!(
                (after - before - gain).abs() < 1e-6,
                "{exchange:?}: from {before} to {after}, but expected {gain}"
            );
            moves += 1;
        }
    }
}

/// Which searches a matrix gets.
#[test]
fn chooses_the_search_by_the_costs() {
    let choice = |kind, cities, seed| {
        let watch = &mut Watch::new(Limit::Kicks(0), &GO);
        match Choice::new(matrix(&case(kind, cities, seed)), watch).unwrap() {
            Choice::Symmetric(_) => "symmetric",
            Choice::WithoutReversals(_) => "without reversals",
            Choice::Both(_) => "both",
        }
    };
    for seed in 0..5 {
        for (kind, expected) in [
            ("distances with a service time", "symmetric"),
            ("nearly symmetric", "both"),
            ("clusters", "both"),
            ("random costs", "without reversals"),
            ("distances with a share per city", "without reversals"),
        ] {
            assert_eq!(choice(kind, 200, seed), expected, "{kind}, seed {seed}");
        }
    }
}

/// What each city adds to its costs is the same for every tour, but it can hide the distances from the
/// search. With it left in, the tours were about twice as long.
#[test]
fn service_times_do_not_make_the_tour_longer() {
    for seed in 0..3 {
        let mut random = Random(seed);
        let xy: Vec<_> = (0..200)
            .map(|_| [random.up_to(1e3), random.up_to(1e3)])
            .collect();
        let service: Vec<_> = (0..200).map(|_| random.up_to(1e5)).collect();
        let distance = |a: usize, b: usize| (xy[a][0] - xy[b][0]).hypot(xy[a][1] - xy[b][1]);
        let length = |service: &[f64]| {
            let costs = (0..200).flat_map(|a| (0..200).map(move |b| (a, b)));
            let costs = costs.map(|(a, b)| distance(a, b) + service[b]).collect();
            let instance = Instance::from_matrix(costs, EndpointMode::RoundTrip).unwrap();
            let trip = instance.search(Limit::Kicks(1_000), 1, None, &GO).unwrap();
            trip.cost - service.iter().sum::<f64>()
        };
        let (with, without) = (length(&service), length(&[0.0; 200]));
        assert!(with < 1.02 * without, "seed {seed}: {with} and {without}");
    }
}

/// Between them, the searches rewrite the same memory. It has room for a dummy city.
#[test]
fn all_searches_share_one_matrix() {
    let case = case("nearly symmetric", 100, 0);
    let original = matrix(&case);
    let bits = |costs: &[f64]| -> Vec<_> { costs.iter().map(|cost| cost.to_bits()).collect() };
    let first = working_copy(original, Vec::new());
    assert!(first.costs.capacity() >= 101 * 101);
    let place = first.costs.as_ptr();
    let prices = (0..200).map(f64::from).collect();
    let priced = PricedArcs::new(first, prices, 1.0, &GO).unwrap();
    let second = working_copy(original, priced.into_memory());
    let averaged = AveragedArcs::new(second, &GO).unwrap();
    let last = working_copy(original, averaged.into_memory());
    assert_eq!(last.costs.as_ptr(), place);
    assert!(bits(&last.costs) == bits(&original.costs));
}

#[test]
fn trying_both_searches_with_fixed_kicks_gives_the_same_result_twice() {
    let case = case("nearly symmetric", 100, 0);
    let search = || case.instance.search(Limit::Kicks(200), 3, None, &GO);
    assert_eq!(search(), search());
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
        let (first, _) = GuidingPrices::of_assignment(costs, &GO).unwrap();
        let before = tree_value(costs, &first.prices);
        let tour = case.instance.greedy_edge_matching(&GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let (guide, _) = first.improved(costs, &mut watch).unwrap();
        let after = tree_value(costs, &guide.prices.prices);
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
        let (prices, _) = GuidingPrices::of_assignment(costs, &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        prices.improved(costs, &mut watch).unwrap().0.unit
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
    let (prices, _) = GuidingPrices::of_assignment(costs, &GO).unwrap();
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
    // The same in both directions, apart from 2% or a share per city.
    let pairs: Vec<_> = (0..400).map(|_| random.up_to(0.9 * largest)).collect();
    let pair = |arc: usize| pairs[(arc / 20).min(arc % 20) * 20 + (arc / 20).max(arc % 20)];
    let nearly_symmetric = (0..400).map(|arc| pair(arc) * (1.0 + random.up_to(0.02)));
    let nearly_symmetric = nearly_symmetric.collect();
    let with_shares = (0..400).map(|arc| pair(arc) + largest / 200.0 * (arc % 20) as f64);
    for costs in [few, many, nearly_symmetric, with_shares.collect()] {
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
