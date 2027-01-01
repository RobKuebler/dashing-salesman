//! Asymmetric instances too large for dynamic programming. `tests/search.rs` checks the search step
//! by step.

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{Case, Random, for_each_case};
use super::memory::most_held;
use super::tour::random_exchange;
use crate::asymmetric::{
    AveragedArcs, Choice, Ends, GuidingPrices, PricedArcs, add_prices, matrix_for_reversals,
    prices_for_path, working_copy,
};
use crate::candidates::{Candidates, spread_out_arcs};
use crate::city_prices::SparseGraph;
use crate::costs::{AnyCosts, Costs, Matrix};
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::search::{Search, full_search, with_errors};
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

/// A round trip with costs of one of the [`KINDS`], or nearly symmetric ones with few connections.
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
            // The same pairs have a connection in both directions: a way around, and about 2 more per city.
            "nearly symmetric with few connections" => {
                let pair = 1e3 * (xy[from][0] + xy[to][0]) % 1.0;
                let next = from.abs_diff(to) == 1 || from.abs_diff(to) == cities - 1;
                if next || pair < 2.0 / cities as f64 {
                    (0.9 + 0.2 * uneven) * distance(xy[from], xy[to])
                } else {
                    1e9
                }
            }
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

/// The end comes before and after the start, because without reversals, all cities after it get other
/// numbers.
const PATHS: [EndpointMode; 5] = [
    EndpointMode::FixedStartAndEnd { start: 0, end: 5 },
    EndpointMode::FixedStartAndEnd { start: 5, end: 3 },
    EndpointMode::FixedStart { start: 0 },
    EndpointMode::FixedStart { start: 4 },
    EndpointMode::FreeEnds,
];

const MODES: [EndpointMode; 4] = [EndpointMode::RoundTrip, PATHS[1], PATHS[3], PATHS[4]];

/// The same with a random service time of up to `most` for entering each city.
fn with_service_times(case: &Case, most: f64) -> Case {
    let mut random = Random(9);
    let mut costs = case.costs.clone();
    let times: Vec<_> = costs.iter().map(|_| random.up_to(most)).collect();
    for row in &mut costs {
        row.iter_mut()
            .zip(&times)
            .for_each(|(cost, time)| *cost += time);
    }
    let name = format!("{}, service times up to {most}", case.name);
    Case::from_matrix(name, costs, case.endpoints)
}

/// The same costs in another endpoint mode.
fn with_ends(case: Case, endpoints: EndpointMode) -> Case {
    let name = format!("{}, {endpoints:?}", case.name);
    Case::from_matrix(name, case.costs, endpoints)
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

/// The same for paths, also with limits about twice the largest gap. With few connections, the gaps say
/// little.
#[test]
fn paths_come_close_to_the_lower_bound() {
    for (kind, limit) in KINDS.into_iter().zip([3.5, 0.12, 3.0, 0.02, 0.5]) {
        for endpoints in PATHS {
            let case = with_ends(case(kind, 100, 0), endpoints);
            let trip = case.instance.search(Limit::Kicks(2_000), 1, None, &GO);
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
    let kinds = [
        ("distances with a service time", 20),
        ("nearly symmetric", 300),
        ("clusters", 300),
    ];
    for ((kind, kicks), endpoints) in kinds.into_iter().flat_map(|kind| MODES.map(|m| (kind, m))) {
        // Twice as often as when this test was written.
        let limit = if endpoints == EndpointMode::FreeEnds {
            4
        } else {
            2
        };
        let mut missed = 0;
        for cities in 6..=14 {
            for seed in 0..20 {
                let case = with_ends(case(kind, cities, seed), endpoints);
                // Up to 14 cities, this is dynamic programming.
                let optimum = case.instance.solve(Duration::ZERO, 0, None, &GO).unwrap();
                let trip = case.instance.search(Limit::Kicks(kicks), 1, None, &GO);
                let excess = trip.unwrap().cost - optimum.cost;
                assert!(excess <= 0.05 * optimum.cost, "{}: {excess}", case.name);
                missed += usize::from(excess > 1e-7 * optimum.cost);
            }
        }
        assert!(
            missed <= limit,
            "{kind}, {endpoints:?}: missed {missed} of 180"
        );
    }
}

/// If the search expected too little from a move, it would only find worse tours, and nothing else would
/// fail. `every_move_with_reversals_matches_a_full_recalculation_in_asymmetric_instances` checks that the
/// change itself is right.
#[test]
fn knows_what_a_reversal_changes_before_making_it() {
    let mut random = Random(1);
    for (cities, endpoints) in [20, 300]
        .into_iter()
        .flat_map(|n| MODES.map(|mode| (n, mode)))
    {
        let case = case("random costs", cities, 0);
        let ends = Ends::new(matrix(&case), endpoints);
        let costs = working_copy(matrix(&case), &ends, Vec::new(), 1, &GO).unwrap();
        let costs = AveragedArcs::<true>::new(costs, ends, 1, &GO).unwrap();
        let cities = costs.cities();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let candidates = Candidates::new(&costs, &mut watch).unwrap().unwrap();
        // Joins the last city to the start.
        let start = costs.locked_edge().map_or(0, |[_, start]| start);
        let order = (0..cities).map(|city| (start + city) % cities);
        let mut order: Vec<_> = order.collect();
        if let Some([last, _]) = costs.locked_edge() {
            order.retain(|&city| city != last);
            order.push(last);
        }
        let mut search = Search::new(&costs, &candidates, order);
        // What the tour would cost if both directions cost their mean, and the ends of the locked edge.
        let look = |search: &Search<_>| {
            let order: Vec<_> = search.tour().map(|city| city as usize).collect();
            let next = |place: usize| order[(place + 1) % cities];
            let mean = |place: usize| costs.cost(order[place], next(place));
            let locked = (0..cities).find(|&place| costs.is_locked(order[place], next(place)));
            ((0..cities).map(mean).sum::<f64>(), locked)
        };
        let mut moves = 0;
        while moves < 500 {
            let (exchange, ..) = random_exchange(&mut random, cities);
            let (mean, locked) = look(&search);
            let mut cuts = (0..exchange.edges()).map(|edge| exchange.position(edge));
            if !exchange.makes_one_tour() || cuts.any(|place| Some(place) == locked) {
                continue;
            }
            let (change, gain) = (search.change(), search.gain_from_skews(&exchange));
            search.apply(&exchange);
            let expected = look(&search).0 - mean - gain;
            let change = search.change() - change;
            assert!(
                (change - expected).abs() < 1e-6,
                "{endpoints:?}, {exchange:?}: {change}, but expected {expected}"
            );
            moves += 1;
        }
    }
}

/// Which searches a matrix gets. Service times cost every tour the same, so they must not change it.
#[test]
fn chooses_the_search_by_the_costs() {
    let choice = |case: &Case| {
        let ends = Ends::new(matrix(case), case.endpoints);
        let changed = ends.merged(working_copy(matrix(case), &ends, Vec::new(), 1, &GO).unwrap());
        let watch = &mut Watch::new(Limit::Kicks(0), &GO);
        match Choice::new(matrix(case), &ends, &changed, 1, watch).unwrap() {
            Choice::Symmetric { .. } => "symmetric",
            Choice::WithoutReversals(_) => "without reversals",
            Choice::Both(_) => "both",
        }
    };
    for (kind, expected) in [
        ("distances with a service time", "symmetric"),
        ("nearly symmetric", "both"),
        ("clusters", "both"),
        ("nearly symmetric with few connections", "both"),
        ("random costs", "without reversals"),
        ("few connections", "both"),
        ("distances with a share per city", "both"),
    ] {
        let round_trips = (0..3).map(|seed| case(kind, 100, seed));
        let paths = PATHS.map(|endpoints| with_ends(case(kind, 100, 0), endpoints));
        for case in round_trips.chain(paths) {
            for service in [0.0, 1e5] {
                let case = with_service_times(&case, service);
                assert_eq!(choice(&case), expected, "{}", case.name);
            }
        }
    }
}

/// The search with reversals chooses among the arcs that the other search already knows. Every city must still
/// have 8 different candidates, without the locked edge, and with the dummy city of a path.
#[test]
fn known_arcs_give_every_city_its_candidates() {
    for kind in [
        "random costs",
        "nearly symmetric",
        "clusters",
        "few connections",
    ] {
        for endpoints in MODES {
            let case = with_ends(case(kind, 100, 0), endpoints);
            let original = matrix(&case);
            let ends = Ends::new(original, endpoints);
            let merged = ends.merged(working_copy(original, &ends, Vec::new(), 1, &GO).unwrap());
            let (prices, _) = GuidingPrices::of_assignment(&merged, 1, &GO).unwrap();
            let copy = working_copy(original, &ends, Vec::new(), 1, &GO).unwrap();
            let costs = AveragedArcs::<true>::new(copy, ends, 1, &GO).unwrap();
            let known = ends.known_before_merging(prices.cheapest.arcs().map(|(_, arc)| arc));
            let watch = &mut Watch::new(Limit::Kicks(0), &GO);
            let candidates = Candidates::among(&costs, &known, watch).unwrap().unwrap();
            for city in 0..costs.cities() {
                let mut others: Vec<_> = (candidates.of(city as u32).iter())
                    .map(|&(_, other)| other as usize)
                    .collect();
                let locked = |&other: &usize| costs.is_locked(city, other);
                assert!(!others.iter().any(locked), "{}: {city}", case.name);
                if let Some(dummy) = costs.dummy_city() {
                    let joined = others.contains(&dummy) || city == dummy;
                    assert!(
                        joined || costs.is_locked(city, dummy),
                        "{}: {city}",
                        case.name
                    );
                }
                others.sort_unstable();
                others.dedup();
                assert_eq!(others.len(), 8, "{}: {city}", case.name);
                assert!(!others.contains(&city), "{}: {city}", case.name);
            }
        }
    }
}

/// Prices guide the search with reversals where each city has a large cost of its own, for round trips and
/// every kind of path, and where most cities have few connections. Elsewhere they make its tours a little
/// worse.
#[test]
fn prices_the_reversals_only_where_it_helps() {
    let priced = |case: &Case| {
        let ends = Ends::new(matrix(case), case.endpoints);
        let changed = ends.merged(working_copy(matrix(case), &ends, Vec::new(), 1, &GO).unwrap());
        let watch = &mut Watch::new(Limit::Kicks(0), &GO);
        match Choice::new(matrix(case), &ends, &changed, 1, watch).unwrap() {
            Choice::Both(guide) => guide.price_reversals,
            _ => panic!("{} does not try both searches", case.name),
        }
    };
    for (kind, plain_too) in [
        ("nearly symmetric", false),
        ("clusters", false),
        ("few connections", true),
    ] {
        let round_trips = (0..3).map(|seed| case(kind, 100, seed));
        let paths = PATHS.map(|endpoints| with_ends(case(kind, 100, 0), endpoints));
        for plain in round_trips.chain(paths) {
            assert_eq!(priced(&plain), plain_too, "{}", plain.name);
            let serviced = with_service_times(&plain, 1e5);
            assert!(priced(&serviced), "{}", serviced.name);
            // The same charged on leaving a city, not on entering it.
            let mut costs = serviced.costs.clone();
            for from in 0..costs.len() {
                for to in 0..from {
                    let there = costs[from][to];
                    costs[from][to] = costs[to][from];
                    costs[to][from] = there;
                }
            }
            let turned =
                Case::from_matrix(format!("{}, turned", serviced.name), costs, plain.endpoints);
            assert!(priced(&turned), "{}", turned.name);
        }
    }
    // What the arcs cost that no path uses says nothing about the cities.
    let endpoints = EndpointMode::FixedStartAndEnd { start: 0, end: 5 };
    let mut costs = case("nearly symmetric", 100, 0).costs;
    for (from, row) in costs.iter_mut().enumerate() {
        if from != 0 {
            row[0] = 1e9;
        }
        if from == 5 {
            row.fill(1e9);
        }
    }
    assert!(!priced(&Case::from_matrix(
        "dear unused arcs".into(),
        costs,
        endpoints
    )));
}

#[test]
fn leaves_the_reversals_unpriced_where_prices_do_not_help() {
    let case = with_service_times(&case("nearly symmetric", 20, 0), 1e5);
    let ends = Ends::new(matrix(&case), case.endpoints);
    let prices = vec![7.0; 40];
    let searched = |price_them| {
        matrix_for_reversals(
            matrix(&case),
            &ends,
            Vec::new(),
            &prices,
            price_them,
            1,
            &GO,
        )
        .unwrap()
        .costs
    };
    assert_eq!(searched(false)[1..20], matrix(&case).costs[1..20]);
    assert_eq!(searched(true)[1], matrix(&case).costs[1] + 14.0);
}

/// A dummy city that looks too dear hides good moves and makes the mean edge larger. In this instance, only
/// leaving the start costs a lot, and entering it even more. No path pays the second, and all pay the first.
#[test]
fn a_dear_start_does_not_make_the_dummy_city_dear() {
    let mut costs = case("distances with a service time", 60, 0).costs;
    let start = 4;
    for (from, row) in costs.iter_mut().enumerate() {
        for (to, cost) in row.iter_mut().enumerate() {
            *cost = (from as f64 - to as f64).abs();
            *cost += if from == start { 1e6 } else { 0.0 } + if to == start { 1e9 } else { 0.0 };
        }
    }
    let case = Case::from_matrix("dear".into(), costs, EndpointMode::FixedStart { start });
    let ends = Ends::new(matrix(&case), case.endpoints);
    let mut watch = Watch::new(Limit::Kicks(0), &GO);
    let choice = Choice::new(matrix(&case), &ends, matrix(&case), 1, &mut watch).unwrap();
    let Choice::Symmetric { prices, equalizing } = choice else {
        panic!("one price per city makes the matrix symmetric");
    };
    let mut priced = working_copy(matrix(&case), &ends, Vec::new(), 1, &GO).unwrap();
    let prices = prices_for_path(&prices, &equalizing, &ends);
    add_prices(&mut priced, &prices, 1, &GO).unwrap();
    let costs = AveragedArcs::<true>::new(priced, ends, 1, &GO).unwrap();
    let to_dummy = (0..60)
        .filter(|&city| city != start)
        .map(|city| costs.cost(city, 60));
    let cheapest = to_dummy.fold(f64::INFINITY, f64::min);
    assert!(cheapest.abs() < 1e-3, "{cheapest}");
    // Otherwise the search would ignore gains that matter.
    assert!(costs.largest() < 1e7, "{}", costs.largest());
}

/// Whatever the user enters for arcs that no path can use, the result stays the same. The exception, which
/// is not tested here: they can hide that one price per city makes the matrix symmetric.
#[test]
fn arcs_into_the_start_and_out_of_the_end_do_not_matter() {
    for kind in ["nearly symmetric", "random costs"] {
        for endpoints in PATHS {
            let (start, end) = match endpoints {
                EndpointMode::FixedStartAndEnd { start, end } => (start, Some(end)),
                EndpointMode::FixedStart { start } => (start, None),
                _ => continue,
            };
            let path = |unused: f64| {
                let mut costs = case(kind, 60, 0).costs;
                for (from, row) in costs.iter_mut().enumerate() {
                    if from != start {
                        row[start] = unused;
                    }
                    if Some(from) == end {
                        row.fill(unused);
                    }
                }
                if let Some(end) = end {
                    costs[start][end] = unused;
                }
                let case = Case::from_matrix(kind.into(), costs, endpoints);
                let trip = case.instance.search(Limit::Kicks(200), 1, None, &GO);
                let trip = trip.unwrap();
                case.check(&trip);
                trip
            };
            let expected = path(500.0);
            for unused in [0.0, 1e9, f64::MAX / 60.001] {
                assert_eq!(path(unused), expected, "{kind}, {endpoints:?}, {unused}");
            }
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

/// The same where the costs are not symmetric apart from that, so both searches are tried. The one with
/// reversals needs prices then, and is the better one here.
///
/// The gaps are in % of the lower bound without service times, and the limits about twice the largest one.
/// These seeds include paths that the search without reversals alone makes up to 34% too long. With few
/// connections, service times make the bound itself weak, so that limit only rules out missing ones at 1e9.
#[test]
fn service_times_do_not_make_asymmetric_tours_longer() {
    for (kind, endpoints, seeds, limit) in [
        ("nearly symmetric", EndpointMode::RoundTrip, 0..3, 2.6),
        (
            "nearly symmetric with few connections",
            EndpointMode::RoundTrip,
            3..5,
            50.0,
        ),
        ("clusters", EndpointMode::RoundTrip, 0..4, 0.7),
        ("clusters", PATHS[1], 0..1, 0.7),
        ("clusters", PATHS[3], 2..4, 0.7),
        ("clusters", EndpointMode::FreeEnds, 0..2, 0.7),
    ] {
        for seed in seeds {
            let plain = with_ends(case(kind, 100, seed), endpoints);
            let case = with_service_times(&plain, 1e5);
            let trip = case.instance.search(Limit::Kicks(1_000), 1, None, &GO);
            let trip = trip.unwrap();
            case.check(&trip);
            let [bound, plain_bound] =
                [&case, &plain].map(|c| c.instance.lower_bound(&GO).unwrap());
            let gap = 100.0 * (trip.cost - bound) / plain_bound;
            assert!(gap < limit, "{}: {gap}%", case.name);
        }
    }
}

/// Between them, the searches rewrite the same memory. It has room for two dummy cities.
#[test]
fn all_searches_share_one_matrix() {
    let case = case("nearly symmetric", 100, 0);
    let original = matrix(&case);
    let bits = |costs: &[f64]| -> Vec<_> { costs.iter().map(|cost| cost.to_bits()).collect() };
    for endpoints in MODES {
        let ends = Ends::new(original, endpoints);
        let first = working_copy(original, &ends, Vec::new(), 1, &GO).unwrap();
        assert!(first.costs.capacity() >= 102 * 102);
        let place = first.costs.as_ptr();
        let first = ends.merged(first);
        let expected = bits(&first.costs);
        let prices = (0..2 * first.cities).map(|price| price as f64).collect();
        let priced = PricedArcs::new(first, prices, 1.0, 1, &GO).unwrap();
        let second = working_copy(original, &ends, priced.into_memory(), 1, &GO).unwrap();
        let averaged = AveragedArcs::<true>::new(second, ends, 1, &GO).unwrap();
        let last =
            ends.merged(working_copy(original, &ends, averaged.into_memory(), 1, &GO).unwrap());
        assert_eq!(last.costs.as_ptr(), place, "{endpoints:?}");
        assert!(bits(&last.costs) == expected, "{endpoints:?}");
    }
}

/// Threads share the rows of a matrix. 600 of them are several blocks, and the last one is not full. Many costs
/// are equal, so the order in which the threads are done must not decide.
#[test]
fn the_number_of_threads_does_not_change_what_is_prepared() {
    let mut random = Random(34);
    let costs: Vec<Vec<_>> = (0..600)
        .map(|_| (0..600).map(|_| random.whole(50)).collect())
        .collect();
    for endpoints in MODES {
        let case = Case::from_matrix("ties".into(), costs.clone(), endpoints);
        let original = matrix(&case);
        let ends = Ends::new(original, endpoints);
        let prepared = |threads: usize| {
            let copy = || working_copy(original, &ends, Vec::new(), threads, &GO).unwrap();
            let merged = ends.merged(copy());
            let (prices, bound) = GuidingPrices::of_assignment(&merged, threads, &GO).unwrap();
            let arcs: Vec<_> = prices.cheapest.arcs().collect();
            let spread = {
                let none = vec![0.0; 2 * merged.cities];
                let costs = PricedArcs::new(merged.clone(), none, 1.0, threads, &GO).unwrap();
                let watch = &mut Watch::new(Limit::Kicks(0), &GO);
                spread_out_arcs(&costs, threads, watch).unwrap().unwrap()
            };
            let averaged = AveragedArcs::<true>::new(copy(), ends, threads, &GO).unwrap();
            (prices.prices, bound, arcs, spread, averaged.into_memory())
        };
        assert!(prepared(1) == prepared(3), "{endpoints:?}");
    }
}

/// In the whole search, on top of the one of the instance. The rest needs little.
#[test]
fn the_search_holds_one_matrix() {
    for (kind, endpoints) in [
        "distances with a service time",
        "nearly symmetric",
        "random costs",
    ]
    .into_iter()
    .flat_map(|kind| MODES.map(|mode| (kind, mode)))
    {
        let case = with_ends(case(kind, 300, 0), endpoints);
        let most = most_held(|| {
            // Only the memory of this thread counts.
            let trip = case.instance.search(Limit::Kicks(20), 1, Some(1), &GO);
            case.check(&trip.unwrap());
        });
        let matrices = most as f64 / (8.0 * 300.0 * 300.0);
        assert!((1.0..1.7).contains(&matrices), "{}: {matrices}", case.name);
    }
}

#[test]
fn trying_both_searches_with_fixed_kicks_gives_the_same_result_twice() {
    for endpoints in MODES {
        let case = with_ends(case("nearly symmetric", 100, 0), endpoints);
        let search = || case.instance.search(Limit::Kicks(200), 3, None, &GO);
        assert_eq!(search(), search());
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
        let (first, _) = GuidingPrices::of_assignment(costs, 1, &GO).unwrap();
        let before = tree_value(costs, &first.prices);
        let tour = case.instance.greedy_edge_matching(&GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        let (guide, _) = first.improved(costs, 1, &mut watch).unwrap();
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
        for endpoints in MODES {
            let case = with_ends(case(kind, 100, 0), endpoints);
            for budget in [0, 1, 10].map(Duration::from_millis) {
                case.check(&case.instance.solve(budget, 0, None, &GO).unwrap());
            }
        }
    }
}

/// The temperature goes by how much dearer the fifth candidate is than the first. That fails if most
/// cities have to use missing connections for it. A tree that costs nothing must not matter: with
/// prices, its cost is a tiny number instead of 0.
#[test]
fn the_unit_of_the_temperature_fits_the_costs() {
    let unit = |costs: &Matrix<false>| {
        let (prices, _) = GuidingPrices::of_assignment(costs, 1, &GO).unwrap();
        let mut watch = Watch::new(Limit::Kicks(0), &GO);
        prices.improved(costs, 1, &mut watch).unwrap().0.unit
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
    let (prices, _) = GuidingPrices::of_assignment(costs, 1, &GO).unwrap();
    let candidates = Candidates::from_arcs(&prices.cheapest);
    let costs = PricedArcs::new(costs.clone(), prices.prices, 1.0, 1, &GO).unwrap();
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
        for endpoints in MODES {
            let case = Case::from_matrix(format!("{endpoints:?}"), costs.clone(), endpoints);
            let trip = case.instance.search(Limit::Kicks(100), 0, None, &GO);
            case.check(&trip.unwrap());
        }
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

/// Every kind of search has to notice it. Otherwise this test would never end.
#[test]
fn stops_every_search_for_paths() {
    for (kind, endpoints) in [
        "distances with a service time",
        "nearly symmetric",
        "random costs",
    ]
    .into_iter()
    .flat_map(|kind| PATHS.map(|mode| (kind, mode)))
    {
        let case = with_ends(case(kind, 100, 0), endpoints);
        let stop = AtomicBool::new(false);
        let result = thread::scope(|scope| {
            let search = scope.spawn(|| case.instance.solve(Duration::MAX, 0, None, &stop));
            thread::sleep(Duration::from_millis(300));
            stop.store(true, Ordering::Relaxed);
            search.join().unwrap()
        });
        assert_eq!(result, Err(Error::Stopped), "{}", case.name);
    }
}

/// One kind for each [`Choice`]: a symmetric matrix behind service times, both searches, and only the one
/// without reversals.
#[test]
fn a_search_that_combines_finds_proven_optima() {
    for kind in [
        "distances with a service time",
        "nearly symmetric",
        "random costs",
    ] {
        for endpoints in MODES {
            let case = with_ends(case(kind, 30, 1), endpoints);
            let (began, budget) = (Instant::now(), Duration::from_millis(500));
            let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
            let trip = case.instance.search_with(watch, 1, Some(2)).unwrap();
            case.check(&trip);
            assert!(began.elapsed() < 2 * budget, "{}", case.name);
            let exact = case.instance.solve_exact(None, &GO).unwrap();
            assert!(exact.proven_optimal);
            assert!(
                trip.cost <= exact.cost * (1.0 + 1e-9),
                "{}: {}",
                case.name,
                trip.cost
            );
        }
    }
}

/// Combining only sees the mean cost of both directions, so its best tour can be a worse one than the first.
#[test]
fn a_good_first_tour_survives_combining_by_mean_costs() {
    let case = case("nearly symmetric", 200, 0);
    let original = matrix(&case);
    let good = case.instance.search(Limit::Kicks(20_000), 1, Some(1), &GO);
    let good = good.unwrap();
    let ends = Ends::new(original, EndpointMode::RoundTrip);
    let matrix = working_copy(original, &ends, Vec::new(), 1, &GO).unwrap();
    let costs = &AveragedArcs::<false>::new(matrix, ends, 1, &GO).unwrap();
    let candidates = Candidates::new(costs, &mut Watch::new(Limit::Kicks(0), &GO));
    let candidates = &candidates.unwrap().unwrap();
    let edges = candidates.edges();
    let new_start = |watch: &mut Watch, random: &mut random::Random| {
        let edges = with_errors(costs, &edges, random);
        greedy_edge_matching_after(costs, EndpointMode::RoundTrip, &edges, watch.stop)
    };
    for seed in 0..5 {
        let (began, budget) = (Instant::now(), Duration::from_millis(100));
        let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
        let first = good.order.clone();
        let order = full_search(
            costs,
            candidates,
            first,
            new_start,
            1,
            watch,
            &mut random::Random(seed),
        )
        .unwrap();
        let cost = case.instance.trip(order).cost;
        assert!(
            cost <= good.cost * (1.0 + 1e-9),
            "{cost} instead of {}",
            good.cost
        );
    }
}
