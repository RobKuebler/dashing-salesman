use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use super::cases::{assert_close, for_each_case};
use super::lower_bound::random_places;
use crate::asymmetric::{AveragedArcs, Ends, working_copy};
use crate::candidates::Candidates;
use crate::cheapest_arcs::CheapestArcs;
use crate::costs::{
    AnyCosts, Coordinates, Costs, Matrix, Rounding, ToNearest, Unrounded, with_costs,
};
use crate::crossover::{
    Contacts, Halves, Member, Population, Stage, combine_tours, cross, different_tours, is_copy,
    pays_off, pays_off_asymmetric, pays_off_with_kicks, random_order,
};
use crate::path::with_round_trip;
use crate::random::Random;
use crate::search::Search;
use crate::watch::{Limit, Watch};
use crate::{EndpointMode, Error, Instance, Metric};

static GO: AtomicBool = AtomicBool::new(false);

const BOTH_STAGES: [Stage; 2] = [Stage::SingleLoops, Stage::Blocks];

fn no_limit() -> Watch<'static> {
    seconds_from_now(3_600.0)
}

fn seconds_from_now(seconds: f64) -> Watch<'static> {
    let (began, budget) = (Instant::now(), Duration::from_secs_f64(seconds));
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
        let mut order = random_order(costs, random);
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
    let locked = |member: &Member| {
        let order = member.order();
        let next = order.iter().cycle().skip(1);
        (order.iter().zip(next))
            .filter(|&(&a, &b)| costs.is_locked(a, b))
            .count()
    };
    let expected = locked(&members[0]);
    let before = best(members);
    let mut population = Population::new(costs, candidates, members, 1);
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
            if costs.is_locked(from, to) {
                return 0.0;
            }
            costs.cost_without_prices(from, to)
        };
        let cost: f64 = (0..order.len()).map(cost).sum();
        assert!(
            (cost - member.cost).abs() <= 1e-9 * cost,
            "{name}: {cost}, not {}",
            member.cost
        );
        assert_eq!(locked(member), expected, "{name}: a locked edge is gone");
    }
    let after = best(members);
    assert!(after <= before, "{name}: from {before} to {after}");
    [before, after]
}

/// Paths have a locked edge or a dummy city, or both. No child may lose them.
#[test]
fn finds_the_optimum_of_small_symmetric_instances_from_random_tours() {
    for_each_case(5..=7, |case| {
        if !case.symmetric() {
            return;
        }
        with_costs!(&case.instance.costs, original => {
            with_round_trip!(original, case.endpoints, costs, open => {
                let candidates = Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
                let random = &mut Random(1);
                let mut tours = random_tours(costs, &candidates, 30, false, random);
                evolve(costs, &candidates, &mut tours, &BOTH_STAGES, random, &case.name);
                let best = tours.iter().min_by(|a, b| a.cost.total_cmp(&b.cost)).unwrap();
                let order = open(best.order());
                assert!(case.has_right_ends(&case.instance.trip(order.clone()).order), "{}", case.name);
                let cost = case.cost(&order);
                assert!(cost - case.brute_force() <= 1e-9 * cost, "{}: {cost}", case.name);
            })
        });
    });
}

/// Combines random tours of an asymmetric instance, and returns the best one.
fn combine_halves<C: Costs>(costs: &C, candidates: &Candidates, name: &str) -> Vec<usize> {
    let halves = &Halves::new(costs);
    let candidates = &halves.candidates(candidates);
    let random = &mut Random(1);
    let mut tours: Vec<_> = (0..30)
        .map(|_| Member::new(halves, halves.split(&random_order(costs, random))))
        .collect();
    evolve(halves, candidates, &mut tours, &BOTH_STAGES, random, name);
    let best = tours.iter().min_by(|a, b| a.cost.total_cmp(&b.cost));
    halves.join(&best.unwrap().order())
}

/// With both forms that the matrix has in the search: the one without reversals, where a path has one city
/// less, and the one with them.
#[test]
fn finds_the_optimum_of_small_asymmetric_instances_from_random_tours() {
    for_each_case(5..=7, |case| {
        let AnyCosts::Asymmetric(original) = &case.instance.costs else {
            return;
        };
        let ends = Ends::new(original, case.endpoints);
        let check = |order: Vec<usize>, form: &str| {
            let trip = case.instance.trip(order);
            case.check(&trip);
            let best = case.brute_force();
            assert!(
                trip.cost - best <= 1e-9 * best,
                "{}, {form}: {}",
                case.name,
                trip.cost
            );
        };

        let merged = ends.merged(working_copy(original, &ends, Vec::new()));
        let none = &vec![0.0; merged.cities];
        let arcs = CheapestArcs::new(&merged, none, none, 8, &GO).unwrap();
        let order = combine_halves(&merged, &Candidates::from_arcs(&arcs), &case.name);
        check(ends.open_merged(order), "without reversals");

        let matrix = working_copy(original, &ends, Vec::new());
        let costs = &AveragedArcs::<true>::new(matrix, ends, &GO).unwrap();
        let candidates = Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
        let order = combine_halves(costs, &candidates, &case.name);
        check(ends.open(order), "with reversals");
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

/// Two parents that differ in the direction of cities 1 and 2 and in that of 5 and 6, and the loops of both.
fn two_turned_pairs() -> ([Member; 2], [Vec<u32>; 2]) {
    let costs = &Coordinates::<Unrounded>::new(random_places(8, 0), 2e6);
    let orders = [vec![0, 1, 2, 3, 4, 5, 6, 7], vec![0, 2, 1, 3, 4, 6, 5, 7]];
    let loops = [vec![0, 1, 3, 2], vec![4, 5, 7, 6]];
    (orders.map(|order| Member::new(costs, order)), loops)
}

#[test]
fn loops_meet_across_edges_that_both_parents_have() {
    let ([first, second], loops) = two_turned_pairs();
    let contacts = Contacts::new([&first, &second], &loops);
    // The loops share no city. They meet over the edges 3-4 and 7-0, which count as part of one of them.
    assert_eq!(contacts.total, [2, 2]);
    assert_eq!(contacts.by_loop, [[(1, 2)], [(0, 2)]]);
}

#[test]
fn a_block_is_not_the_whole_second_parent() {
    let ([first, second], loops) = two_turned_pairs();
    let contacts = Contacts::new([&first, &second], &loops);
    // Both loops together would leave no city between edges of different parents.
    for middle in [0, 1] {
        let block = contacts.block(&loops, middle, &mut no_limit(), &mut Random(1));
        assert_eq!(block.unwrap(), [middle]);
    }
}

#[test]
fn a_copy_costs_the_same_and_exchanges_at_least_half_of_the_difference() {
    assert!(is_copy(0.0, 4, 4, 1e-6));
    assert!(is_copy(-1e-7, 2, 4, 1e-6));
    assert!(!is_copy(0.0, 1, 4, 1e-6));
    assert!(!is_copy(-1.0, 4, 4, 1e-6));
}

#[test]
fn uses_all_the_time_and_never_returns_a_worse_tour() {
    // On a line, the first tour is optimal, and all tours soon cost the same.
    let places = (0..40).map(|x| [f64::from(x), 0.0]).collect();
    let costs = &Coordinates::<Unrounded>::new(places, 39.0);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let (began, budget) = (Instant::now(), Duration::from_millis(300));
    let watch = &mut Watch::new(Limit::Time { began, budget }, &GO);
    let order = combine_tours(
        costs,
        candidates,
        (0..40).collect(),
        1,
        watch,
        &mut Random(1),
    )
    .unwrap();
    assert!(began.elapsed() >= budget);
    assert_close(Member::new(costs, order).cost, 78.0, "a line");
}

#[test]
fn cities_in_one_place_end_in_time() {
    let costs = &Coordinates::<Unrounded>::new(vec![[1.0, 2.0]; 500], 0.0);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let watch = &mut seconds_from_now(0.3);
    let order = combine_tours(
        costs,
        candidates,
        (0..500).collect(),
        1,
        watch,
        &mut Random(1),
    )
    .unwrap();
    assert!(watch.now() < Duration::from_secs(2), "{:?}", watch.now());
    assert_eq!(Member::new(costs, order).cost, 0.0);
}

#[test]
fn the_first_tours_leave_time_to_combine_them() {
    // So many cities that a single tour takes longer than the whole budget, on fast computers too.
    let costs = &Coordinates::<Unrounded>::new(random_places(60_000, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let first = Member::new(costs, (0..60_000).collect());
    let watch = &mut seconds_from_now(1.0);
    let new_tour = |watch: &mut Watch, random: &mut Random| {
        let order = random_order(costs, random);
        Ok(Search::improved(costs, candidates, order, watch)?.0.order())
    };
    let tours = different_tours(costs, first, new_tour, 1, watch, &mut Random(1)).unwrap();
    assert!(
        watch.now() < Duration::from_millis(800),
        "{:?}",
        watch.now()
    );
    assert_eq!(tours.len(), 1, "a tour is only half improved");
    let Limit::Time { budget, .. } = watch.limit else {
        unreachable!()
    };
    assert_eq!(budget, Duration::from_secs(1));
}

/// As many tours for the same number of cities, whether they are split into halves or not.
#[test]
fn the_number_of_tours_goes_by_the_time_per_city() {
    let costs = &Coordinates::<Unrounded>::new(random_places(1_000, 0), 2e6);
    let halves = &Halves::new(costs);
    let any_order = |watch: &mut Watch, random: &mut Random| {
        watch.look()?;
        Ok(random_order(costs, random))
    };
    let split =
        |watch: &mut Watch, random: &mut Random| Ok(halves.split(&any_order(watch, random)?));
    let first: Vec<_> = (0..1_000).collect();
    // 50 microseconds per tour and city, but the clock runs on until the first look at it.
    for (budget, expected) in [(5.0, 100), (10.0, 200), (60.0, 300), (0.5, 20)] {
        let random = &mut Random(1);
        let watch = &mut seconds_from_now(budget);
        let tours = different_tours(
            costs,
            Member::new(costs, first.clone()),
            any_order,
            1,
            watch,
            random,
        );
        assert_eq!(tours.unwrap().len(), expected);
        let watch = &mut seconds_from_now(budget);
        let whole = Member::new(halves, halves.split(&first));
        let tours = different_tours(halves, whole, split, 1, watch, random);
        assert_eq!(tours.unwrap().len(), expected);
    }
}

#[test]
fn a_pair_of_very_different_tours_does_not_outlast_the_time() {
    let costs = &Coordinates::<Unrounded>::new(random_places(50_000, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let random = &mut Random(1);
    let mut tours = random_tours(costs, candidates, 3, false, random);
    let mut population = Population::new(costs, candidates, &mut tours, 1);
    let watch = &mut seconds_from_now(0.2);
    population.evolve(Stage::Blocks, watch, random).unwrap();
    assert!(watch.now() < Duration::from_secs(1), "{:?}", watch.now());
}

#[test]
fn stops_at_once_if_the_stop_flag_is_set() {
    let costs = &Coordinates::<Unrounded>::new(random_places(50, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    let stop = &AtomicBool::new(true);
    let watch = &mut Watch::new(Limit::Time { began, budget }, stop);
    let result = combine_tours(
        costs,
        candidates,
        (0..50).collect(),
        1,
        watch,
        &mut Random(1),
    );
    assert_eq!(result, Err(Error::Stopped));
}

#[test]
fn combines_only_with_enough_time_and_not_too_many_cities() {
    let limit = |milliseconds| Limit::Time {
        began: Instant::now(),
        budget: Duration::from_millis(milliseconds),
    };
    let some = &Coordinates::<Unrounded>::new(random_places(1_000, 0), 2e6);
    let largest = &Coordinates::<Unrounded>::new(vec![[0.0; 2]; 10_000], 0.0);
    let too_many = &Coordinates::<Unrounded>::new(vec![[0.0; 2]; 10_001], 0.0);
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start: 0, end: 1 },
        EndpointMode::FixedStart { start: 0 },
        EndpointMode::FreeEnds,
    ] {
        // The dummy city of a path does not count.
        with_round_trip!(some, endpoints, costs, _open => {
            assert!(pays_off(costs, limit(3_000), 1), "{endpoints:?}");
            assert!(!pays_off(costs, limit(2_999), 1), "{endpoints:?}");
            assert!(!pays_off(costs, Limit::Kicks(u64::MAX), 1), "{endpoints:?}");
        });
        with_round_trip!(largest, endpoints, costs, _open => {
            assert!(pays_off(costs, limit(30_000), 1), "{endpoints:?}");
        });
        with_round_trip!(too_many, endpoints, costs, _open => {
            assert!(!pays_off(costs, limit(1_000_000), 1), "{endpoints:?}");
        });
    }
    // Only the number of cities counts, so the matrix can stay empty.
    let matrix = |cities| Matrix::<true> {
        costs: Vec::new(),
        cities,
        largest: 1.0,
    };
    assert!(pays_off(&matrix(1_000), limit(3_000), 1));
    assert!(!pays_off(&matrix(1_000), limit(2_999), 1));
    assert!(pays_off(&matrix(1_500), limit(1_000_000), 1));
    assert!(!pays_off(&matrix(1_501), limit(1_000_000), 1));
    assert!(pays_off_asymmetric(&matrix(1_000), limit(5_000)));
    assert!(!pays_off_asymmetric(&matrix(1_000), limit(4_999)));
    assert!(pays_off_asymmetric(&matrix(1_500), limit(1_000_000)));
    assert!(!pays_off_asymmetric(&matrix(1_501), limit(1_000_000)));
}

/// With several threads, one kicks and the others combine if there is not enough time for all of them to combine.
#[test]
fn several_threads_combine_and_kick_with_less_time() {
    let milliseconds = |budget| Limit::Time {
        began: Instant::now(),
        budget: Duration::from_millis(budget),
    };
    let cities = |cities| Coordinates::<Unrounded>::new(vec![[0.0; 2]; cities], 0.0);
    assert!(pays_off_with_kicks(&cities(1_000), milliseconds(400)));
    assert!(!pays_off_with_kicks(&cities(1_000), milliseconds(399)));
    assert!(pays_off_with_kicks(&cities(10_000), milliseconds(4_000)));
    assert!(!pays_off_with_kicks(&cities(10_001), milliseconds(10_000)));

    let xy = random_places(200, 0);
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start: 7, end: 3 },
        EndpointMode::FixedStart { start: 7 },
        EndpointMode::FreeEnds,
    ] {
        let instance =
            Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints).unwrap();
        for threads in [1, 2, 3] {
            let watch = &mut seconds_from_now(0.3);
            let trip = instance.search_with(watch, 1, Some(threads)).unwrap();
            assert_eq!(
                watch.combined_on,
                instance.threads(Some(threads)) - 1,
                "{endpoints:?}"
            );
            let mut order = trip.order;
            match endpoints {
                EndpointMode::FixedStartAndEnd { start, end } => {
                    assert_eq!([order[0], order[199]], [start, end]);
                }
                EndpointMode::FixedStart { start } => assert_eq!(order[0], start),
                EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
            }
            order.sort_unstable();
            assert!(order.into_iter().eq(0..200), "{endpoints:?}");
        }
    }
}

#[test]
fn kicking_and_combining_stops_if_the_stop_flag_is_set() {
    let xy = random_places(10_000, 0);
    let instance = Instance::from_coordinates(xy, Metric::Euclidean, EndpointMode::RoundTrip);
    let instance = &instance.unwrap();
    let stop = &AtomicBool::new(false);
    // Just not enough for all threads to combine.
    let (began, budget) = (Instant::now(), Duration::from_secs(29));
    let result = thread::scope(|scope| {
        let search =
            scope.spawn(move || instance.search(Limit::Time { began, budget }, 0, Some(2), stop));
        // By now, both threads search.
        thread::sleep(Duration::from_secs(3));
        stop.store(true, Ordering::Relaxed);
        search.join().unwrap()
    });
    assert_eq!(result, Err(Error::Stopped));
    assert!(began.elapsed() < Duration::from_secs(15));
}

/// The whole search with enough time to combine tours, against the proven optimum. The instances are too large for kicks
/// to be unnecessary, and small enough for the exact solve.
#[test]
fn a_search_that_combines_finds_proven_optima_in_every_endpoint_mode() {
    let xy = random_places(40, 0);
    let matrix: Vec<_> = xy
        .iter()
        .flat_map(|a| xy.iter().map(move |b| (a[0] - b[0]).hypot(a[1] - b[1])))
        .collect();
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start: 7, end: 3 },
        EndpointMode::FixedStart { start: 7 },
        EndpointMode::FreeEnds,
    ] {
        for (instance, threads) in [
            (
                Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints),
                1,
            ),
            (
                Instance::from_coordinates(xy.clone(), Metric::Euclidean, endpoints),
                2,
            ),
            (Instance::from_matrix(matrix.clone(), endpoints), 1),
            (Instance::from_matrix(matrix.clone(), endpoints), 2),
        ] {
            let instance = instance.unwrap();
            let watch = &mut seconds_from_now(0.4);
            let trip = instance.search_with(watch, 1, Some(threads)).unwrap();
            let exact = instance.solve_exact(None, &GO).unwrap();
            assert!(exact.proven_optimal);
            assert!(
                trip.cost <= exact.cost * (1.0 + 1e-9),
                "{endpoints:?}: {}",
                trip.cost
            );
            assert_eq!(
                watch.combined_on,
                instance.threads(Some(threads)),
                "{endpoints:?}"
            );
        }
    }
}

/// Several threads are worth it up to 31,623 cities, from the same time per city (ticket 11).
#[test]
fn several_threads_combine_larger_instances() {
    let limit = |milliseconds| Limit::Time {
        began: Instant::now(),
        budget: Duration::from_millis(milliseconds),
    };
    let cities = |cities| Coordinates::<Unrounded>::new(vec![[0.0; 2]; cities], 0.0);
    assert!(pays_off(&cities(10_000), limit(30_000), 4));
    assert!(!pays_off(&cities(10_000), limit(29_999), 4));
    assert!(pays_off(&cities(10_001), limit(30_003), 2));
    assert!(!pays_off(&cities(10_001), limit(1_000_000), 1));
    assert!(pays_off(&cities(31_623), limit(94_869), 2));
    assert!(!pays_off(&cities(31_623), limit(94_868), 2));
    assert!(!pays_off(&cities(31_624), limit(1_000_000), 4));
}

/// All pairs of a generation see the tours from its start, so it does not matter which thread takes which.
fn check_generations<C: Costs>(costs: &C, candidates: &Candidates, orders: &[Vec<usize>]) {
    let results: Vec<_> = [2, 3, 8]
        .into_iter()
        .map(|threads| {
            let random = &mut Random(1);
            let tours = orders.iter().map(|order| Member::new(costs, order.clone()));
            let mut tours: Vec<_> = tours.collect();
            let mut population = Population::new(costs, candidates, &mut tours, threads);
            for stage in [Stage::SingleLoops, Stage::Blocks] {
                population.evolve(stage, &mut no_limit(), random).unwrap();
            }
            tours.iter().map(Member::order).collect::<Vec<_>>()
        })
        .collect();
    assert_ne!(results[0], orders);
    assert_eq!(results[0], results[1]);
    assert_eq!(results[0], results[2]);
}

#[test]
fn any_number_of_threads_gives_the_same_generations() {
    let costs = &Coordinates::<Unrounded>::new(random_places(300, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let tours = random_tours(costs, candidates, 30, true, &mut Random(1));
    let orders: Vec<_> = tours.iter().map(Member::order).collect();
    check_generations(costs, candidates, &orders);
    let halves = &Halves::new(costs);
    let orders: Vec<_> = orders.iter().map(|order| halves.split(order)).collect();
    check_generations(halves, &halves.candidates(candidates), &orders);
}

#[test]
fn several_threads_find_the_proven_optimum_and_keep_the_locked_edge() {
    let xy = random_places(60, 0);
    let instance = Instance::from_coordinates(
        xy.clone(),
        Metric::Euclidean,
        EndpointMode::FixedStartAndEnd { start: 7, end: 3 },
    );
    let exact = instance.unwrap().solve_exact(None, &GO).unwrap();
    let costs = &Coordinates::<Unrounded>::new(xy, 2e6);
    with_round_trip!(costs, EndpointMode::FixedStartAndEnd { start: 7, end: 3 }, path, open => {
        let candidates = &Candidates::new(path, &mut no_limit()).unwrap().unwrap();
        let first = random_order(path, &mut Random(2));
        let watch = &mut seconds_from_now(0.5);
        let order = combine_tours(path, candidates, first, 4, watch, &mut Random(1)).unwrap();
        let trip = open(order);
        assert_eq!((trip[0], trip[trip.len() - 1]), (7, 3));
        let cost: f64 = trip.windows(2).map(|pair| path.cost_without_prices(pair[0], pair[1])).sum();
        assert!(cost <= exact.cost * (1.0 + 1e-9), "{cost}, not {}", exact.cost);
    });
}

#[test]
fn several_threads_stop_at_once_if_the_stop_flag_is_set() {
    let costs = &Coordinates::<Unrounded>::new(random_places(500, 0), 2e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let stop = AtomicBool::new(true);
    let (began, budget) = (Instant::now(), Duration::from_secs(3_600));
    let watch = &mut Watch::new(Limit::Time { began, budget }, &stop);
    let result = combine_tours(
        costs,
        candidates,
        (0..500).collect(),
        4,
        watch,
        &mut Random(1),
    );
    assert_eq!(result, Err(Error::Stopped));
    assert!(began.elapsed() < Duration::from_secs(60));
}

/// Four copies of the same tour after different kicks, and what the best one costs.
fn kicked_copies<C: Costs>(costs: &C, candidates: &Candidates, kicks: u64) -> (Vec<Member>, f64) {
    let watch = || Watch::new(Limit::Kicks(kicks), &GO);
    let first = random_order(costs, &mut Random(7));
    let (first, cooling) = Search::improved(costs, candidates, first, &mut watch()).unwrap();
    let copies: Vec<_> = (0..4)
        .map(|seed| {
            let mut search = Search::new(costs, candidates, first.order());
            search.skip_local_search();
            let done = |left| left <= 0.0;
            (search.run(cooling, 0, done, &mut watch(), &mut Random(seed))).unwrap();
            Member::new(costs, search.order())
        })
        .collect();
    let best = copies.iter().map(|copy| copy.cost);
    let best = best.fold(f64::INFINITY, f64::min);
    (copies, best)
}

#[test]
fn crossing_kicked_copies_of_a_tour_adds_up_what_they_gained() {
    let xy = random_places(400, 0);
    let original = &Coordinates::<Unrounded>::new(xy, 1.5e6);
    for endpoints in [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start: 3, end: 90 },
        EndpointMode::FixedStart { start: 5 },
        EndpointMode::FreeEnds,
    ] {
        with_round_trip!(original, endpoints, costs, open => {
            let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
            let (copies, best) = kicked_copies(costs, candidates, 200);
            let crossed = cross(costs, candidates, copies, &mut no_limit(), &mut Random(1)).unwrap();
            let order = crossed.order();
            let real = Member::new(costs, order.clone());
            assert!((real.cost - crossed.cost).abs() <= 1e-9 * real.cost);
            assert!(crossed.cost < best, "{endpoints:?}: {} is not below {best}", crossed.cost);
            let mut cities = order.clone();
            cities.sort_unstable();
            assert!(cities.into_iter().eq(0..costs.cities()), "{endpoints:?}: {order:?}");
            let next = order.iter().cycle().skip(1);
            let locked = order.iter().zip(next).filter(|&(&a, &b)| costs.is_locked(a, b)).count();
            assert_eq!(locked, usize::from(costs.locked_edge().is_some()), "{endpoints:?}");
            // Without the right ends, `open` panics or the path would be another one.
            assert_eq!(open(order).len(), 400);
        });
    }
}

/// One round, because in several ones the threads would also gain from going on with the best tour.
#[test]
fn kicking_and_crossing_beats_the_best_thread_and_stops_when_told() {
    let xy = random_places(1_500, 0);
    let costs = &Coordinates::<Unrounded>::new(xy, 1.5e6);
    let candidates = &Candidates::new(costs, &mut no_limit()).unwrap().unwrap();
    let search = || {
        let first = random_order(costs, &mut Random(7));
        Search::improved(costs, candidates, first, &mut no_limit()).unwrap()
    };
    let cost = |order: Vec<usize>| Member::new(costs, order).cost;
    let watch = || Watch::new(Limit::Kicks(1_000), &GO);
    for seed in 1..=6 {
        let (kicked, cooling) = search();
        let kicked = kicked.finish(cooling, 4, &mut watch(), &mut Random(seed));
        let kicked = cost(kicked.unwrap());
        let (crossed, cooling) = search();
        let crossed = crossed.kick_and_cross(cooling, 4, 1, &mut watch(), &mut Random(seed));
        let crossed = cost(crossed.unwrap());
        assert!(
            crossed < kicked,
            "seed {seed}: {crossed} is not below {kicked}"
        );
    }

    let stop = AtomicBool::new(true);
    let (began, budget) = (Instant::now(), Duration::from_secs(60));
    let watch = &mut Watch::new(Limit::Time { began, budget }, &stop);
    let (stopped, cooling) = search();
    let stopped = stopped.kick_and_cross(cooling, 4, 3, watch, &mut Random(1));
    assert!(stopped.is_err());
    assert!(began.elapsed() < Duration::from_secs(30));
}
