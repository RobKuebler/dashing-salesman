use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::cases::{assert_close, for_each_case};
use super::lower_bound::random_places;
use crate::candidates::Candidates;
use crate::costs::{Coordinates, Costs, Rounding, ToNearest, Unrounded, with_costs};
use crate::crossover::{Member, Population, Stage, combine_tours, pays_off};
use crate::path::with_round_trip;
use crate::random::Random;
use crate::search::Search;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error, Instance, Metric};

static GO: AtomicBool = AtomicBool::new(false);

const BOTH_STAGES: [Stage; 2] = [Stage::SingleLoops, Stage::Blocks];

fn no_limit() -> Watch<'static> {
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    Watch::new(Limit::Time { began, budget }, &GO)
}

/// Tours in random orders, after the local search if `improved`.
fn random_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    count: usize,
    improved: bool,
    random: &mut Random,
) -> Vec<Member> {
    let mut tour = || {
        let mut order: Vec<_> = (0..costs.cities()).collect();
        random.shuffle(&mut order);
        if improved {
            let search = Search::improved(costs, candidates, order, &mut no_limit());
            order = search.unwrap().0.order();
        }
        Member::new(costs, order)
    };
    (0..count).map(|_| tour()).collect()
}

/// Evolves the tours and returns the cost of the best one before and after. Fails if one of them is not a
/// tour, does not cost what it says, or if the best one got dearer.
fn evolve<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    members: &mut Vec<Member>,
    stages: &[Stage],
    random: &mut Random,
    name: &str,
) -> [f64; 2] {
    let best = |members: &[Member]| {
        let costs = members.iter().map(|member| member.cost);
        costs.fold(f64::INFINITY, f64::min)
    };
    let before = best(members);
    let mut population = Population::new(costs, candidates, members);
    for &stage in stages {
        population.evolve(stage, &mut no_limit(), random).unwrap();
    }
    for member in &*members {
        let order = member.tour.order();
        let mut cities = order.to_vec();
        cities.sort_unstable();
        assert!(
            cities.into_iter().eq(0..costs.cities() as u32),
            "{name}: {order:?}"
        );
        let cost = |i: usize| {
            let [from, to] = [i, (i + 1) % order.len()].map(|i| order[i] as usize);
            costs.cost_without_prices(from, to)
        };
        let cost: f64 = (0..order.len()).map(cost).sum();
        assert!(
            (cost - member.cost).abs() <= 1e-9 * cost,
            "{name}: {cost}, not {}",
            member.cost
        );
    }
    let after = best(members);
    assert!(after <= before, "{name}: from {before} to {after}");
    [before, after]
}

#[test]
fn finds_the_optimum_of_small_instances_from_random_tours() {
    for_each_case(5..=7, |case| {
        if case.endpoints != EndpointMode::RoundTrip || !case.symmetric() {
            return;
        }
        with_costs!(&case.instance.costs, costs => {
            let candidates = Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
            let random = &mut Random(1);
            let mut tours = random_tours(costs, &candidates, 60, false, random);
            let [_, cost] = evolve(costs, &candidates, &mut tours, &BOTH_STAGES, random, &case.name);
            assert!(cost - case.brute_force() <= 1e-9 * cost, "{}: {cost}", case.name);
        });
    });
}

#[test]
fn finds_the_proven_optimum_of_60_cities() {
    let xy = random_places(60, 0);
    let costs = &Coordinates::<ToNearest>::new(xy.clone(), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let random = &mut Random(1);
    let mut tours = random_tours(costs, candidates, 100, false, random);
    let [_, cost] = evolve(
        costs,
        candidates,
        &mut tours,
        &BOTH_STAGES,
        random,
        "60 cities",
    );
    let instance = Instance::from_coordinates(xy, Metric::Rounded, EndpointMode::RoundTrip);
    let exact = instance.unwrap().solve_exact(None, &GO).unwrap();
    assert!(exact.proven_optimal);
    assert_eq!(cost, exact.cost);
}

fn check_larger<R: Rounding>(cities: usize, clusters: usize) {
    let costs = &Coordinates::<R>::new(random_places(cities, clusters), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let random = &mut Random(1);
    let mut tours = random_tours(costs, candidates, 30, true, random);
    let name = format!("{cities} cities, {clusters} clusters");
    let [before, after] = evolve(costs, candidates, &mut tours, &BOTH_STAGES, random, &name);
    assert!(after < before, "{name}: still {after}");
}

#[test]
fn makes_better_tours_out_of_those_of_the_local_search() {
    for (cities, clusters) in [(200, 0), (200, 6)] {
        check_larger::<Unrounded>(cities, clusters);
        check_larger::<ToNearest>(cities, clusters);
    }
}

#[test]
fn blocks_of_loops_still_help_when_single_loops_no_longer_do() {
    let costs = &Coordinates::<Unrounded>::new(random_places(400, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let helped = (1..=4).any(|seed| {
        let random = &mut Random(seed);
        let mut tours = random_tours(costs, candidates, 20, true, random);
        evolve(
            costs,
            candidates,
            &mut tours,
            &[Stage::SingleLoops],
            random,
            "single loops",
        );
        let [before, after] = evolve(
            costs,
            candidates,
            &mut tours,
            &[Stage::Blocks],
            random,
            "blocks",
        );
        after < before
    });
    assert!(helped);
}

#[test]
fn uses_all_the_time_and_never_returns_a_worse_tour() {
    // On a line, the first tour is optimal, and all tours soon cost the same.
    let places = (0..40).map(|x| [f64::from(x), 0.0]).collect();
    let costs = &Coordinates::<Unrounded>::new(places, 39.0);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let (began, budget) = (Instant::now(), Duration::from_millis(300));
    let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
    let order = combine_tours(costs, candidates, (0..40).collect(), watch, &mut Random(1)).unwrap();
    assert!(began.elapsed() >= budget);
    assert_close(Member::new(costs, order).cost, 78.0, "a line");
}

#[test]
fn stops_at_once_if_the_stop_flag_is_set() {
    let costs = &Coordinates::<Unrounded>::new(random_places(50, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    let stop = &AtomicBool::new(true);
    let watch = &mut Watch::new(Limit::Time { began, budget }, stop);
    let result = combine_tours(costs, candidates, (0..50).collect(), watch, &mut Random(1));
    assert_eq!(result, Err(Error::Stopped));
}

#[test]
fn only_round_trips_with_coordinates_and_enough_time_are_worth_it() {
    let costs = &Coordinates::<Unrounded>::new(random_places(1_000, 0), 2e6);
    let limit = |milliseconds| Limit::Time {
        began: Instant::now(),
        budget: Duration::from_millis(milliseconds),
    };
    assert!(pays_off(costs, limit(3_000)));
    assert!(!pays_off(costs, limit(2_999)));
    assert!(!pays_off(costs, Limit::Kicks(u64::MAX)));
    for endpoints in [
        EndpointMode::FixedStartAndEnd { start: 0, end: 1 },
        EndpointMode::FixedStart { start: 0 },
        EndpointMode::FreeEnds,
    ] {
        let worth_it =
            with_round_trip!(costs, endpoints, path, _open => pays_off(path, limit(10_000)));
        assert!(!worth_it, "{endpoints:?}");
    }
}
