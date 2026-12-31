//! The search behind the heuristic solve. It improves a tour until no small move helps, then
//! changes it at random places, repairs it, and keeps or undoes the result, until the time is up.

use std::collections::VecDeque;
use std::iter;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::candidates::Candidates;
use crate::city_prices::city_prices;
use crate::costs::{Costs, Priced};
use crate::crossover::{
    Member, combine, combine_tours, cross, pays_off, pays_off_with_kicks, random_order,
    time_for_tours,
};
use crate::error::Error;
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::instance::EndpointMode;
use crate::long_edges::LongEdges;
use crate::path::with_round_trip;
use crate::pieces::{AbandonOnPanic, cost_of, search_in_pieces};
use crate::random::Random;
use crate::running_sums::RunningSums;
use crate::tour::{Exchange, MAX_EDGES, Tour};
use crate::watch::{Limit, Watch};

/// The most edges a move exchanges if it may reverse stretches.
pub(crate) const EDGES_WITH_REVERSALS: usize = 4;
/// How many candidates such a move tries for its first, second and third new edge.
const BREADTH: [usize; EDGES_WITH_REVERSALS - 1] = [8, 8, 3];
/// The same without reversals. Moves then exchange 3 or 5 edges.
const BREADTH_ONE_WAY: [usize; MAX_EDGES - 1] = [5, 5, 3, 3];

/// How many steps from candidate to candidate lie between the places that a kick changes.
const WALK_STEPS: usize = 10;
/// Half of the kicks begin at the worst placed of this many random cities.
const CITIES_TO_COMPARE: usize = 8;
/// A kick cuts the tour into four stretches and visits them in the order 1, 4, 3, 2 without
/// reversing any (a double bridge). This is the end that each end gets joined to.
const DOUBLE_BRIDGE: [u8; 8] = [5, 4, 7, 6, 1, 0, 3, 2];
/// Without reversals, a kick swaps two neighbouring stretches with at most this many cities together.
const CITIES_TO_SWAP: usize = 50;
/// The end that each end gets joined to by that.
const SWAP: [u8; 6] = [3, 4, 5, 0, 1, 2];

/// Route kicks get at most this share of the time after the first local search.
const ROUTE_KICK_SHARE: f64 = 0.6;
/// A route kick takes the cheapest of this many random ways to reconnect its edges.
const WAYS_TO_RECONNECT: usize = 4;

/// The temperature the kicks start with, in mean edges.
const MATRIX_TEMPERATURE: f64 = 0.3;
/// The same for coordinates, for each millisecond of time budget per city.
const TEMPERATURE_PER_MILLISECOND: f64 = 0.1;
/// The same for route kicks, up to one millisecond per city, and never less than for local kicks. Their
/// edges are so long that the temperature of local kicks would only let through what makes the tour
/// cheaper at once. Then the search would keep the first tour that no single route kick improves.
const ROUTE_TEMPERATURE: f64 = 4.0;
/// The temperature without reversals, but in the [unit](Costs::temperature_unit) of their costs.
const ASYMMETRIC_TEMPERATURE: f64 = 0.1;
/// Stands in for the clock if the number of kicks is fixed.
const KICKS_PER_MILLISECOND: f64 = 20.0;

/// With coordinates and at least this many cities, several threads search pieces of one tour. Otherwise
/// each one kicks a whole tour.
pub(crate) const CITIES_FOR_PIECES: usize = 10_000;

/// PROTOTYPE, not for main: a number from the environment.
pub(crate) fn knob(name: &str, default: f64) -> f64 {
    let value = std::env::var(name).ok();
    value.map_or(default, |value| value.parse().expect("a number"))
}

/// Finds a very good tour or path for a symmetric instance. Paths need at least 6 cities,
/// because a kick would not find four places to cut in shorter ones.
///
/// Where [combining tours](combine_tours) is the better choice, all `threads` share that. With less time
/// and coordinates, one of them [kicks](Search::kick_and_combine) meanwhile. With even less, each one
/// kicks a tour of its own, or a [piece](search_in_pieces) of a large one.
pub(crate) fn find_order<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    // Builds a tour or path that begins with the given edges.
    let start = |first: &[[u32; 2]], stop: &AtomicBool| {
        greedy_edge_matching_after(costs, endpoints, first, stop)
    };
    with_round_trip!(costs, endpoints, tour_costs, open => {
        find_tour(tour_costs, start, threads, watch, seed).map(open)
    })
}

/// Finds a very good round trip. `start` builds an order of the real cities that begins with the
/// given edges.
fn find_tour<C: Costs>(
    costs: &C,
    start: impl Fn(&[[u32; 2]], &AtomicBool) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let start = |first: &[[u32; 2]], watch: &Watch| {
        let mut order = start(first, watch.stop)?;
        // The dummy city closes the path. If it is locked to the start, the path begins there.
        order.extend(costs.dummy_city());
        Ok(order)
    };
    let first = start(&[], watch)?;
    let random = &mut Random(seed);
    // Up to 3 cities, all tours cost the same.
    if costs.cities() <= 3 {
        return Ok(first);
    }
    let Some(xy) = costs.coordinates() else {
        return match Candidates::new(costs, watch)? {
            Some(candidates) => {
                let (search, cooling) = Search::improved(costs, &candidates, first, watch)?;
                if pays_off(costs, watch.limit, threads) {
                    let first = search.order();
                    return combine_tours(costs, &candidates, first, threads, watch, random);
                }
                search.finish(cooling, threads, watch, random)
            }
            None => Ok(first),
        };
    };
    let Some((prices, closest)) = city_prices(costs, xy, watch)? else {
        return Ok(first);
    };
    let priced = &Priced::new(costs, prices);
    let closest = move |city| closest.of(city).collect();
    let Some(candidates) = Candidates::starting_with(priced, closest, watch)? else {
        return Ok(first);
    };
    // Prices make a much better start than distances alone. The first one was only for the case that
    // the time runs out.
    let mut edges = candidates.edges();
    if let Some(dummy) = costs.dummy_city() {
        edges.retain(|edge| !edge.contains(&(dummy as u32)));
    }
    let begin = start(&edges, watch)?;
    let (search, cooling) = Search::improved(priced, &candidates, begin, watch)?;
    // PROTOTYPE, not for main. DS_WAY=crossN kicks on all threads and crosses their tours N times. feedN does
    // that three times in N percent of the time, and then combines the result with new tours. mix and combine
    // are what `solve` does, but without its limits.
    let way = std::env::var("DS_WAY").unwrap_or_default();
    if let Some(rounds) = way.strip_prefix("cross") {
        let rounds = rounds.parse().expect("a number of rounds");
        return search.kick_and_cross(cooling, threads, rounds, watch, random);
    }
    if let Some(percent) = way.strip_prefix("feed") {
        let share: f64 = percent.parse().expect("percent");
        let Limit::Time { began, budget } = watch.limit else {
            panic!("combining needs a time limit");
        };
        watch.look()?;
        let kicking = budget.saturating_sub(watch.elapsed).mul_f64(share / 100.0);
        let budget = watch.elapsed + kicking;
        let part = &mut Watch::new(Limit::Time { began, budget }, watch.stop);
        let first = search.kick_and_cross(cooling, threads, 3, part, random)?;
        return combine_tours(priced, &candidates, first, threads, watch, random);
    }
    if way == "flow" {
        // Kicks for DS_KICK milliseconds per city, then combines tours if there is time for enough of them. With
        // DS_NOISE, those start from greedy tours for slightly wrong distances, and otherwise from random orders.
        let Limit::Time { began, budget } = watch.limit else {
            panic!("combining needs a time limit");
        };
        let noise = knob("DS_NOISE", 0.0);
        let new_tour = |watch: &mut Watch, random: &mut Random| {
            let order = if noise > 0.0 {
                let mut costly: Vec<_> = (edges.iter())
                    .map(|&edge| {
                        let [a, b] = edge.map(|city| city as usize);
                        let wrong = noise * random.unit() * priced.cost_without_prices(a, b);
                        (priced.cost(a, b) + wrong, edge)
                    })
                    .collect();
                costly.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let edges: Vec<_> = costly.into_iter().map(|(_, edge)| edge).collect();
                start(&edges, watch)?
            } else {
                random_order(priced, random)
            };
            Ok(Search::improved(priced, &candidates, order, watch)?
                .0
                .order())
        };
        let merge = knob("DS_MERGE", 0.0) as usize;
        let mut search = search;
        if merge > 0 {
            // Every thread merges some new tours into the first one, and then they merge their results.
            let first = &search.order();
            let (limit, stop) = (watch.limit, watch.stop);
            let merged = thread::scope(|scope| {
                let threads: Vec<_> = (0..threads)
                    .map(|_| {
                        let mut random = Random(random.next());
                        let candidates = &candidates;
                        let new_tour = &new_tour;
                        scope.spawn(move || {
                            let watch = &mut Watch::new(limit, stop);
                            let mut best = Member::new(priced, first.clone());
                            for _ in 0..merge {
                                let other = Member::new(priced, new_tour(watch, &mut random)?);
                                best = cross(
                                    priced,
                                    candidates,
                                    vec![best, other],
                                    watch,
                                    &mut random,
                                )?;
                            }
                            Ok(best)
                        })
                    })
                    .collect();
                let merged = threads.into_iter().map(|thread| thread.join().unwrap());
                merged.collect::<Result<Vec<_>, Error>>()
            })?;
            let before = search.cost;
            let best = cross(priced, &candidates, merged, watch, random)?;
            if std::env::var("DS_VERBOSE").is_ok() {
                eprintln!(
                    "merged {before:.0} to {:.0} by {:?}",
                    best.cost,
                    watch.now()
                );
            }
            search = Search::improved(priced, &candidates, best.order(), watch)?.0;
        }
        watch.look()?;
        let kicking =
            Duration::from_secs_f64(knob("DS_KICK", 0.2) * costs.real_cities() as f64 / 1000.0);
        if knob("DS_ONCE", 0.0) > 0.0 {
            // The unified flow: one population of as many tours as there is time for, then kicks until the end.
            let first = search.order();
            let threads = threads.max(1);
            let order = combine(priced, &candidates, first, new_tour, threads, watch, random)?;
            if std::env::var("DS_VERBOSE").is_ok() {
                let cost = Member::new(priced, order.clone()).cost;
                eprintln!("combined to {cost:.0} by {:?}", watch.now());
            }
            let (search, cooling) = Search::improved(priced, &candidates, order, watch)?;
            let rounds = knob("DS_ROUNDS", 3.0) as usize;
            return search.kick_and_cross(cooling, threads, rounds, watch, random);
        }
        let until = watch.elapsed + kicking;
        let rest = budget.saturating_sub(until);
        let rounds = knob("DS_ROUNDS", 3.0) as usize;
        if !time_for_tours(rest, costs.real_cities(), threads) {
            return search.kick_and_cross(cooling, threads, rounds, watch, random);
        }
        let part = &mut Watch::new(
            Limit::Time {
                began,
                budget: until,
            },
            watch.stop,
        );
        let first = search.kick_and_cross(cooling, threads, rounds, part, random)?;
        return combine(priced, &candidates, first, new_tour, threads, watch, random);
    }
    if way == "mix" {
        return search.kick_and_combine(cooling, threads, watch, random);
    }
    if way == "combine" {
        return combine_tours(priced, &candidates, search.order(), threads, watch, random);
    }
    if way == "kick" {
        return search.finish(cooling, threads, watch, random);
    }
    assert!(way.is_empty(), "unknown DS_WAY {way}");
    if pays_off(priced, watch.limit, threads) {
        return combine_tours(priced, &candidates, search.order(), threads, watch, random);
    }
    if threads > 1 && pays_off_with_kicks(priced, watch.limit) {
        return search.kick_and_combine(cooling, threads, watch, random);
    }
    if threads == 1 || costs.real_cities() < CITIES_FOR_PIECES {
        return search.finish(cooling, threads, watch, random);
    }
    let order = search.order();
    drop(search);
    search_in_pieces(priced, &candidates, order, threads, cooling, watch, random)
}

/// How the temperature falls: evenly from the first kick to the last one.
#[derive(Clone, Copy)]
pub(crate) struct Cooling {
    /// When the first kick came, counted from the beginning of the call.
    pub(crate) began: Duration,
    /// The temperature of local kicks then, in mean edges or the [unit](Costs::temperature_unit) of the costs.
    pub(crate) start: f64,
    /// The same for route kicks.
    pub(crate) route_start: f64,
}

pub(crate) struct Search<'a, C> {
    costs: &'a C,
    candidates: &'a Candidates,
    tour: Tour,
    /// Only for coordinates, and only once [`find_long_edges`](Self::find_long_edges) was called.
    long_edges: Option<LongEdges<'a, C>>,
    /// What the edges of the tour cost more than the mean of both directions, added up from position 0
    /// on. Stays empty if the costs are not [skewed](Costs::SKEWED).
    skews: RunningSums,
    /// The cities where a move may help, because something changed there. Each at most once.
    queue: VecDeque<u32>,
    queued: Vec<bool>,
    /// PROTOTYPE: DS_B1 to DS_B3 instead of BREADTH.
    breadth: [usize; 3],
    stretch: usize,
    route_share: f64,
    /// The edges that the move being tried takes out, in the order it does so.
    removed: [Removed; MAX_EDGES],
    /// What the tour cost at the last [`keep`](Self::keep), without the locked edge, and apart from
    /// rounding errors. Prices only count if [`Costs::cost_without_prices`] does not know them. For a
    /// piece of a tour, this is the cost of the whole one. If the costs are [skewed](Costs::SKEWED), the
    /// [direction](Self::goes_backwards) of the tour counts.
    cost: f64,
    /// How many edges cost that much.
    edges: usize,
    /// What it costs more now.
    change: f64,
    /// A move has to gain more than this, so that rounding errors never look like a gain.
    tolerance: f64,
}

/// A tour edge that a move takes out. The move arrives at `near` over a new edge and goes on from
/// `far` over the next one.
#[derive(Clone, Copy, Default)]
struct Removed {
    near: u32,
    far: u32,
    /// Whether `far` comes after `near` in the tour.
    forwards: bool,
    /// The position of the city that comes first in the tour.
    position: u32,
}

impl<'a, C: Costs> Search<'a, C> {
    /// Starts from the order `start` of at least 4 cities, or 3 without reversals.
    pub(crate) fn new(costs: &'a C, candidates: &'a Candidates, start: Vec<usize>) -> Self {
        let cities = start.len();
        let tour = Tour::new(start.into_iter().map(|city| city as u32).collect());
        let cost = |&city: &u32| {
            let [from, to] = [city, tour.next(city)].map(|city| city as usize);
            if costs.is_locked(from, to) {
                return 0.0;
            }
            // The changes are the same with and without prices, so the total stays without them.
            costs.cost_without_prices(from, to)
        };
        let mut search = Self {
            costs,
            candidates,
            queue: tour.order().iter().copied().collect(),
            queued: vec![true; cities],
            cost: tour.order().iter().map(cost).sum(),
            edges: cities,
            tour,
            long_edges: None,
            skews: RunningSums::default(),
            stretch: knob("DS_SEG", 0.0) as usize,
            route_share: knob("DS_ROUTE", ROUTE_KICK_SHARE),
            breadth: ["DS_B1", "DS_B2", "DS_B3"]
                .map(|name| knob(name, 0.0) as usize)
                .iter()
                .zip(BREADTH)
                .map(|(&own, usual)| if own > 0 { own } else { usual })
                .collect::<Vec<_>>()
                .try_into()
                .unwrap(),
            removed: Default::default(),
            change: 0.0,
            tolerance: 0.0,
        };
        if C::SKEWED {
            search.skews = RunningSums::new(cities, |position| search.skew_at(position));
            search.cost -= search.saved_by_skews();
        }
        search.keep();
        search
    }

    /// Runs the first local search. Everything is as for [`new`](Self::new).
    pub(crate) fn improved(
        costs: &'a C,
        candidates: &'a Candidates,
        start: Vec<usize>,
        watch: &mut Watch,
    ) -> Result<(Self, Cooling), Error> {
        let mut search = Self::new(costs, candidates, start);
        search.improve_all(watch, true)?;
        let [start, route_start] = search.start_temperatures(watch.limit);
        let cooling = Cooling {
            began: watch.elapsed,
            start,
            route_start,
        };
        Ok((search, cooling))
    }

    /// Kicks the tour until the time is up, and returns it. Each thread does that with a copy of its own,
    /// and the best tour wins. The first one makes the same kicks as one thread alone.
    pub(crate) fn finish(
        mut self,
        cooling: Cooling,
        threads: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        let (costs, candidates) = (self.costs, self.candidates);
        let (limit, stop) = (watch.limit, watch.stop);
        let abandoned = &AtomicBool::new(false);
        let done = |left| left <= 0.0 || abandoned.load(Ordering::Relaxed);
        // From another source, so that the first thread gets the same numbers as alone.
        let mut seeds = Random(!random.0);
        let others: Vec<_> = (1..threads)
            .map(|_| (self.order(), Random(seeds.next())))
            .collect();
        let (_, order) = thread::scope(|scope| {
            let others: Vec<_> = (others.into_iter())
                .filter_map(|(order, mut random)| {
                    let search = move || {
                        let _guard = AbandonOnPanic(abandoned);
                        let mut search = Self::new(costs, candidates, order);
                        search.skip_local_search();
                        let watch = &mut Watch::new(limit, stop);
                        search.run(cooling, 0, done, watch, &mut random)?;
                        Ok((search.cost, search.order()))
                    };
                    // If the system has no thread left, there is one tour less.
                    thread::Builder::new().spawn_scoped(scope, search).ok()
                })
                .collect();
            let _guard = AbandonOnPanic(abandoned);
            self.run(cooling, 0, done, watch, random)?;
            let mut best = (self.cost, self.order());
            for thread in others {
                let found: Result<_, Error> =
                    thread.join().unwrap_or_else(|panic| resume_unwind(panic));
                let found = found?;
                if found.0 < best.0 {
                    best = found;
                }
            }
            Ok(best)
        })?;
        Ok(order)
    }

    /// Kicks the tour on one thread and combines tours on all others, until the time is up. Returns the better
    /// result. Needs at least 2 threads and symmetric costs.
    pub(crate) fn kick_and_combine(
        self,
        cooling: Cooling,
        threads: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        let (costs, candidates, first) = (self.costs, self.candidates, self.order());
        let (limit, stop) = (watch.limit, watch.stop);
        let mut own = Random(random.next());
        thread::scope(|scope| {
            let kick = move || self.finish(cooling, 1, &mut Watch::new(limit, stop), &mut own);
            // If the system has no thread left, combining has to do.
            let kicked = thread::Builder::new().spawn_scoped(scope, kick).ok();
            let combined = combine_tours(costs, candidates, first, threads - 1, watch, random)?;
            let Some(kicked) = kicked else {
                return Ok(combined);
            };
            let kicked = kicked.join().unwrap_or_else(|panic| resume_unwind(panic))?;
            let kicks_win = cost_of(costs, &kicked) < cost_of(costs, &combined);
            Ok(if kicks_win { kicked } else { combined })
        })
    }

    /// PROTOTYPE: all threads kick the same tour in their own way. After each round their tours are
    /// [crossed](cross), which adds up what they gained, and all go on with the result.
    pub(crate) fn kick_and_cross(
        self,
        cooling: Cooling,
        threads: usize,
        rounds: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        /// The share of each round that crossing may take. Only the last one needs it to be kept free.
        const FOR_CROSSING: f64 = 0.03;
        let (costs, candidates) = (self.costs, self.candidates);
        let (limit, stop) = (watch.limit, watch.stop);
        let reserve = match limit {
            Limit::Time { .. } => FOR_CROSSING / rounds as f64,
            Limit::Kicks(_) => 0.0,
        };
        let mut best = Member::new(costs, self.order());
        let mut kicks = 0;
        for round in 1..=rounds {
            let until = reserve + (1.0 - reserve) * (1.0 - round as f64 / rounds as f64);
            let order = best.order();
            let kicked = thread::scope(|scope| {
                let threads: Vec<_> = (0..threads)
                    .map(|_| {
                        let (order, mut random) = (order.clone(), Random(random.next()));
                        scope.spawn(move || {
                            let mut search = Self::new(costs, candidates, order);
                            search.skip_local_search();
                            let watch = &mut Watch::new(limit, stop);
                            let done = |left| left <= until;
                            let kicks = search.run(cooling, kicks, done, watch, &mut random)?;
                            Ok((kicks, Member::new(costs, search.order())))
                        })
                    })
                    .collect();
                let kicked = (threads.into_iter())
                    .map(|thread| thread.join().unwrap_or_else(|panic| resume_unwind(panic)));
                kicked.collect::<Result<Vec<_>, Error>>()
            })?;
            let made = kicked.iter().map(|&(kicks, _)| kicks);
            kicks = made.max().expect("there is at least one thread");
            let costs_before: Vec<_> = kicked.iter().map(|(_, tour)| tour.cost).collect();
            let began = watch.now();
            let tours = iter::once(best).chain(kicked.into_iter().map(|(_, tour)| tour));
            best = cross(costs, candidates, tours.collect(), watch, random)?;
            if std::env::var("DS_VERBOSE").is_ok() {
                let took = watch.now() - began;
                eprintln!(
                    "round {round}: {kicks} kicks, {costs_before:.0?} to {:.0}, {took:?}",
                    best.cost
                );
            }
        }
        Ok(best.order())
    }

    /// For a tour that is locally optimal already.
    pub(crate) fn skip_local_search(&mut self) {
        self.queue.clear();
        self.queued.fill(false);
    }

    /// Makes this tour a piece of one with `edges` edges that cost `cost`. All pieces measure in
    /// mean edges of the whole one.
    pub(crate) fn belongs_to(&mut self, cost: f64, edges: usize) {
        (self.cost, self.edges) = (cost, edges);
        self.keep();
    }

    /// The tour, in its [direction](Self::goes_backwards) if the costs are [skewed](Costs::SKEWED).
    pub(crate) fn order(&self) -> Vec<usize> {
        let mut order: Vec<_> = self.tour().map(|city| city as usize).collect();
        if C::SKEWED && self.goes_backwards() {
            order.reverse();
        }
        order
    }

    /// Whether the tour goes the other way than its array. Only for [skewed](Costs::SKEWED) costs: a
    /// locked edge gives the direction, and otherwise the cheaper one counts.
    fn goes_backwards(&self) -> bool {
        match self.costs.locked_edge() {
            Some([from, to]) => self.tour.next(from as u32) != to as u32,
            None => self.skews.total() > 0.0,
        }
    }

    /// How much less the tour costs than the mean of both directions.
    fn saved_by_skews(&self) -> f64 {
        let forwards = self.skews.total();
        if self.goes_backwards() {
            forwards
        } else {
            -forwards
        }
    }

    /// What an edge of the tour cost on average at the last [`keep`](Self::keep). Prices count as in `cost`.
    pub(crate) fn mean_edge(&self) -> f64 {
        self.cost / self.edges as f64
    }

    pub(crate) fn tour(&self) -> impl Iterator<Item = u32> {
        self.tour.order().iter().copied()
    }

    /// Lists the long edges of the tour for the route kicks. From here on, the list follows it.
    pub(crate) fn find_long_edges(&mut self) {
        if self.costs.coordinates().is_some() {
            let order = self.tour.order();
            let piece = self.edges != order.len();
            let mean_edge = piece.then(|| self.mean_edge());
            self.long_edges = Some(LongEdges::new(
                self.costs,
                self.candidates,
                order,
                mean_edge,
            ));
        }
    }

    #[cfg(test)]
    pub(crate) fn long_edges(&self) -> &[[u32; 2]] {
        self.long_edges.as_ref().map_or(&[], LongEdges::list)
    }

    /// What the tour costs more than at the last [`keep`](Self::keep).
    #[cfg(test)]
    pub(crate) fn change(&self) -> f64 {
        self.change
    }

    /// Kicks the tour until `done`, which gets the share of the time that is left. There were
    /// `kicks` before, and the return value counts them too.
    pub(crate) fn run(
        &mut self,
        cooling: Cooling,
        kicks: u64,
        done: impl Fn(f64) -> bool,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<u64, Error> {
        self.find_long_edges();
        let began = watch.now();
        // The time that route kicks took so far.
        let mut route_kicks = Duration::ZERO;
        let mut kicks = kicks;
        loop {
            watch.time_is_up()?;
            let left = watch.share_left(cooling.began, kicks);
            if done(left) {
                return Ok(kicks);
            }
            let temperature = cooling.start * left;
            // With a fixed number of kicks this clock stands still, so every local kick follows a
            // route kick.
            let now = watch.now();
            if route_kicks <= (now - began).mul_f64(self.route_share) && self.route_kick(random) {
                self.finish_kick(cooling.route_start * left, watch, random)?;
                route_kicks += watch.now() - now;
            }
            self.kick(random);
            self.finish_kick(temperature, watch, random)?;
            kicks += 1;
        }
    }

    /// Repairs the tour after a kick, and keeps or undoes the result.
    fn finish_kick(
        &mut self,
        temperature: f64,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<(), Error> {
        self.improve_all(watch, false)?;
        // Worse tours are accepted too, less and less often.
        let unit = self.costs.temperature_unit();
        let limit = temperature * unit.unwrap_or_else(|| self.mean_edge());
        if self.change <= 0.0 || random.unit() < (-self.change / limit).exp() {
            self.keep();
        } else {
            self.undo();
        }
        Ok(())
    }

    /// What local kicks and route kicks start with.
    fn start_temperatures(&self, limit: Limit) -> [f64; 2] {
        // Without coordinates there are no route kicks.
        if !C::SYMMETRIC {
            return [ASYMMETRIC_TEMPERATURE; 2];
        }
        if self.costs.coordinates().is_none() {
            return [MATRIX_TEMPERATURE; 2];
        }
        let milliseconds = match limit {
            Limit::Time { budget, .. } => budget.div_duration_f64(Duration::from_millis(1)),
            Limit::Kicks(kicks) => kicks as f64 / KICKS_PER_MILLISECOND,
        };
        let per_city = milliseconds / self.queued.len() as f64;
        let start = (TEMPERATURE_PER_MILLISECOND * per_city).clamp(0.1, 1.0);
        [start, (ROUTE_TEMPERATURE * per_city.min(1.0)).max(start)]
    }

    /// Makes all moves since the last call final.
    pub(crate) fn keep(&mut self) {
        self.tour.keep();
        if let Some(long_edges) = &mut self.long_edges {
            long_edges.keep();
        }
        self.cost = (self.cost + self.change).max(0.0);
        self.change = 0.0;
        // This follows the tour because the starting tour may use missing connections at a huge
        // cost. Measured by those, no later gain would count.
        self.tolerance = (1e-7 * self.mean_edge()).max(1e-12 * self.costs.largest());
    }

    /// Takes back all moves since the last [`keep`](Self::keep).
    pub(crate) fn undo(&mut self) {
        while let Some(written) = self.tour.undo() {
            self.update_skews(written);
        }
        if let Some(long_edges) = &mut self.long_edges {
            long_edges.undo();
        }
        self.change = 0.0;
    }

    /// The local search: improves the tour until no city is left in the queue or the time is up.
    ///
    /// With `keep`, every move is final at once. The first local search needs that, because
    /// remembering its moves would take a lot of memory, even those of a single city.
    pub(crate) fn improve_all(&mut self, watch: &mut Watch, keep: bool) -> Result<(), Error> {
        while !watch.time_is_up()? {
            let Some(city) = self.next_in_queue() else {
                break;
            };
            while self.improve(city) {
                if keep {
                    self.keep();
                    if watch.time_is_up()? {
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    pub(crate) fn next_in_queue(&mut self) -> Option<u32> {
        let city = self.queue.pop_front()?;
        self.queued[city as usize] = false;
        Some(city)
    }

    /// Carries out the first move found that begins at `city` and makes the tour cheaper. Returns
    /// whether there is one.
    pub(crate) fn improve(&mut self, city: u32) -> bool {
        [true, false].into_iter().any(|forwards| {
            let edge = self.edge_at(city, forwards);
            self.removed[0] = edge;
            if !C::SYMMETRIC {
                return self.extend_one_way(1, self.cost_along(edge.near, edge.far, forwards));
            }
            !self.is_locked(edge.near, edge.far) && self.extend(1, self.cost(edge.near, edge.far))
        })
    }

    /// Tries all ways to go on with a move that takes out `count` edges so far. `gain` is what
    /// these cost more than the new edges between them.
    ///
    /// Nothing is written to the tour before a move is complete and known to help.
    fn extend(&mut self, count: usize, gain: f64) -> bool {
        let first = self.removed[0].near;
        let from = self.removed[count - 1].far;
        let neighbours = [self.tour.next(from), self.tour.prev(from)];
        let candidates = self.candidates;
        for &(cost, to) in candidates.of(from).iter().take(self.breadth[count - 1]) {
            let gain = gain - cost;
            if gain <= self.tolerance {
                break;
            }
            if neighbours.contains(&to) {
                continue;
            }
            for forwards in [true, false] {
                let edge = self.edge_at(to, forwards);
                let taken = |removed: &Removed| removed.position == edge.position;
                if self.removed[..count].iter().any(taken) || self.is_locked(edge.near, edge.far) {
                    continue;
                }
                self.removed[count] = edge;
                let gain = gain + self.cost(edge.near, edge.far);
                // If the move is back at its first city, no edge can close it.
                if edge.far != first {
                    let closed = gain - self.cost(edge.far, first);
                    if closed > self.tolerance {
                        let exchange = self.exchange(count + 1);
                        if exchange.makes_one_tour()
                            && (!C::SKEWED
                                || closed + self.gain_from_skews(&exchange) > self.tolerance)
                        {
                            self.apply(&exchange);
                            return true;
                        }
                    }
                }
                if count + 1 < EDGES_WITH_REVERSALS && self.extend(count + 1, gain) {
                    return true;
                }
            }
        }
        false
    }

    /// The same as [`extend`](Self::extend) without reversals. All removed edges go the same way
    /// along the tour, so the stretches between them only change places. No stretch is reversed.
    fn extend_one_way(&mut self, count: usize, gain: f64) -> bool {
        let Removed {
            near: first,
            forwards,
            ..
        } = self.removed[0];
        let from = self.removed[count - 1].far;
        let candidates = self.candidates;
        // Going forwards, `from` has lost the edge into it, and otherwise the one out of it.
        let candidates = if forwards {
            candidates.into(from)
        } else {
            candidates.of(from)
        };
        for &(cost, to) in candidates.iter().take(BREADTH_ONE_WAY[count - 1]) {
            let gain = gain - cost;
            if gain <= self.tolerance {
                break;
            }
            let edge = self.edge_at(to, forwards);
            let taken = |removed: &Removed| removed.position == edge.position;
            if self.removed[..count].iter().any(taken) {
                continue;
            }
            self.removed[count] = edge;
            let gain = gain + self.cost_along(edge.near, edge.far, forwards);
            // Without reversals, only an odd number of edges can be exchanged for one tour. If the
            // move is back at its first city, no edge can close it.
            if count % 2 == 0
                && edge.far != first
                && gain - self.cost_along(first, edge.far, forwards) > self.tolerance
            {
                let exchange = self.exchange(count + 1);
                if exchange.makes_one_tour() {
                    self.apply(&exchange);
                    return true;
                }
            }
            if count + 1 < MAX_EDGES && self.extend_one_way(count + 1, gain) {
                return true;
            }
        }
        false
    }

    /// The tour edge from `city` to the city after or before it.
    // The innermost loop spends much of its time here, and the compiler does not inline it by
    // itself.
    #[inline(always)]
    fn edge_at(&self, city: u32, forwards: bool) -> Removed {
        let mut position = self.tour.position(city);
        let far = if forwards {
            self.tour.next(city)
        } else {
            position = position
                .checked_sub(1)
                .unwrap_or(self.queued.len() as u32 - 1);
            self.tour.city_at(position)
        };
        Removed {
            near: city,
            far,
            forwards,
            position,
        }
    }

    /// The move that takes out the first `count` of the removed edges, and joins the far city of
    /// each one to the near city of the next.
    fn exchange(&self, count: usize) -> Exchange {
        let removed = &self.removed[..count];
        let mut positions = [0; MAX_EDGES];
        let mut ends = [[0; 2]; MAX_EDGES];
        for (edge, ends) in removed.iter().zip(&mut ends) {
            let earlier = |other: &&Removed| other.position < edge.position;
            let number = removed.iter().filter(earlier).count();
            positions[number] = edge.position;
            let (near, far) = (!edge.forwards, edge.forwards);
            *ends = [near, far].map(|second| (2 * number + usize::from(second)) as u8);
        }
        let mut joined = [0; 2 * MAX_EDGES];
        for i in 0..count {
            let (far, near) = (ends[i][1], ends[(i + 1) % count][0]);
            joined[usize::from(far)] = near;
            joined[usize::from(near)] = far;
        }
        Exchange::new(&positions[..count], &joined[..2 * count])
    }

    pub(crate) fn apply(&mut self, exchange: &Exchange) {
        let ends = self.tour.ends(exchange);
        for (end, &other) in exchange.joined().iter().enumerate() {
            // Every edge has two ends, but counts once.
            if end % 2 == 0 {
                self.change -= self.cost(ends[end], ends[end + 1]);
            }
            let other = usize::from(other);
            if end < other {
                // The even ends are those that edges leave.
                self.change += self.cost_along(ends[end], ends[other], end % 2 == 0);
            }
            let city = ends[end];
            if !self.queued[city as usize] {
                self.queued[city as usize] = true;
                self.queue.push_back(city);
            }
        }
        if let Some(long_edges) = &mut self.long_edges {
            long_edges.apply(exchange, &ends);
        }
        let saved = if C::SKEWED {
            self.saved_by_skews()
        } else {
            0.0
        };
        let written = self.tour.apply(exchange);
        if C::SKEWED {
            self.update_skews(written);
            self.change += saved - self.saved_by_skews();
        }
    }

    /// Has to be called after these cities in the tour were written: the first position, and how many
    /// there are.
    fn update_skews(&mut self, (first, count): (usize, usize)) {
        if C::SKEWED {
            let cities = self.queued.len();
            let mut skews = std::mem::take(&mut self.skews);
            // The edge into the first one has changed too.
            let before = (first + cities - 1) % cities;
            skews.update(before, count + 1, |position| self.skew_at(position));
            self.skews = skews;
        }
    }

    /// The skew of the edge that begins at `position`.
    fn skew_at(&self, position: usize) -> f64 {
        let city = self.tour.city_at(position as u32);
        self.skew(city, self.tour.next(city))
    }

    /// What a move that [makes one tour](Exchange::makes_one_tour) saves on top of the mean costs of
    /// its edges. In every stretch it reverses, the skew changes its sign. The cheaper direction of a
    /// tour costs as much less than the mean as the skews add up to, so larger sums are better. With a
    /// locked edge, the direction is given, and changes if the stretch with that edge is reversed.
    pub(crate) fn gain_from_skews(&self, exchange: &Exchange) -> f64 {
        let ends = self.tour.ends(exchange);
        let edges = exchange.edges();
        // The edges between two that are taken out.
        let stretch = |number: usize| {
            let begin = self.skews.first(exchange.position(number) + 1);
            if number + 1 < edges {
                self.skews.first(exchange.position(number + 1)) - begin
            } else {
                self.skews.total() - begin + self.skews.first(exchange.position(0))
            }
        };
        // The stretch with the locked edge, and whether the tour goes backwards.
        let mut lock = self.costs.locked_edge().map(|edge| {
            let backwards = self.goes_backwards();
            // Where the edge begins in the array. Stretch 0 comes after the first edge taken out, and
            // what lies before that belongs to the last stretch.
            let place = self.tour.position(edge[usize::from(backwards)] as u32);
            let before = (0..edges).filter(|&number| exchange.position(number) < place as usize);
            ((before.count() + edges - 1) % edges, backwards)
        });
        let mut after = 0.0;
        let mut end = 1;
        loop {
            let other = exchange.across(end);
            // Odd ends are where stretches begin.
            after += if end % 2 == 1 {
                stretch(end / 2)
            } else {
                if let Some((locked, backwards)) = &mut lock {
                    *backwards ^= *locked == other / 2;
                }
                -stretch(other / 2)
            };
            end = usize::from(exchange.joined()[other]);
            after += self.skew(ends[other], ends[end]);
            if end == 1 {
                let saved = match lock {
                    Some((_, true)) => after,
                    Some((_, false)) => -after,
                    None => after.abs(),
                };
                return saved - self.saved_by_skews();
            }
        }
    }

    /// Changes the tour around a random place, whether that helps or not.
    pub(crate) fn kick(&mut self, random: &mut Random) {
        if !C::SYMMETRIC {
            return self.swap_stretches(random);
        }
        let first = self.place_to_kick(random);
        let mut positions = [self.place_to_cut(first); 4];
        if self.stretch > 0 {
            // PROTOTYPE: three neighbouring stretches with at most this many cities each change places.
            let cities = self.queued.len();
            let most = self.stretch.min((cities - 1) / 3);
            loop {
                for i in 1..positions.len() {
                    let next = (positions[i - 1] as usize + 1 + random.below(most)) % cities;
                    positions[i] = self.place_to_cut(self.tour.city_at(next as u32));
                }
                let mut sorted = positions;
                sorted.sort_unstable();
                if sorted.windows(2).all(|two| two[0] < two[1]) {
                    return self.apply(&Exchange::new(&sorted, &DOUBLE_BRIDGE));
                }
            }
        }
        for i in 1..positions.len() {
            let mut city = first;
            let mut steps = 0;
            // Every city has at least 3 candidates, so the walk always gets to a new place.
            while steps < WALK_STEPS || positions[..i].contains(&self.place_to_cut(city)) {
                let candidates = self.candidates.of(city);
                let next = candidates[random.below(candidates.len())].1;
                // A dummy city leads to places all over the tour, and changes that are far apart
                // take long to repair.
                // Without one, the first condition holds at compile time.
                if self.costs.dummy_city().is_none() || (next as usize) < self.costs.real_cities() {
                    city = next;
                    steps += 1;
                }
            }
            positions[i] = self.place_to_cut(city);
        }
        positions.sort_unstable();
        self.apply(&Exchange::new(&positions, &DOUBLE_BRIDGE));
    }

    /// The kick without reversals: swaps two neighbouring stretches at a random place. Needs 3
    /// cities.
    fn swap_stretches(&mut self, random: &mut Random) {
        let cities = self.queued.len();
        let before = random.below(cities);
        let most = CITIES_TO_SWAP.min(cities - 1);
        // Two different numbers from 1 to `most`. The smaller one is where the first stretch ends.
        let one = 1 + random.below(most);
        let mut other = 1 + random.below(most - 1);
        other += usize::from(other >= one);
        let position = |steps| ((before + steps) % cities) as u32;
        let mut positions = [0, one, other].map(position);
        positions.sort_unstable();
        self.apply(&Exchange::new(&positions, &SWAP));
    }

    /// The position of the edge after `city`, or of the one before if that one is locked.
    #[inline]
    fn place_to_cut(&self, city: u32) -> u32 {
        if self.costs.locked_edge().is_some() && self.is_locked(city, self.tour.next(city)) {
            self.tour.position(self.tour.prev(city))
        } else {
            self.tour.position(city)
        }
    }

    /// Reconnects a few long edges that lie close together, whether that helps or not. This changes
    /// the route between clusters, which local kicks rarely do. Returns `false` if there are not
    /// enough long edges.
    pub(crate) fn route_kick(&mut self, random: &mut Random) -> bool {
        let Some(long_edges) = &self.long_edges else {
            return false;
        };
        let edges = long_edges.choose(random);
        if edges.is_empty() {
            return false;
        }
        let first = |&[a, b]: &[u32; 2]| if self.tour.next(a) == b { a } else { b };
        let position = |edge| self.tour.position(first(edge));
        let mut positions: Vec<_> = edges.iter().map(position).collect();
        positions.sort_unstable();
        let exchange = (0..WAYS_TO_RECONNECT)
            .map(|_| {
                let exchange = reconnect(&positions, random);
                (self.cost_of_new_edges(&exchange), exchange)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("there is at least one way")
            .1;
        self.apply(&exchange);
        true
    }

    fn cost_of_new_edges(&self, exchange: &Exchange) -> f64 {
        let ends = self.tour.ends(exchange);
        let joined = exchange.joined().iter().map(|&end| usize::from(end));
        joined
            .enumerate()
            .filter(|(end, other)| end < other)
            .map(|(end, other)| self.cost(ends[end], ends[other]))
            .sum()
    }

    fn place_to_kick(&self, random: &mut Random) -> u32 {
        let cities = self.costs.real_cities();
        let mut place = random.below(cities) as u32;
        if self.costs.coordinates().is_some() && random.below(2) == 0 {
            let mut worst = self.detour(place);
            for _ in 1..CITIES_TO_COMPARE {
                let city = random.below(cities) as u32;
                let detour = self.detour(city);
                if detour > worst {
                    (place, worst) = (city, detour);
                }
            }
        }
        place
    }

    /// How much more it costs to go from `city` to the next one than to its cheapest candidate. No
    /// kick can change that at a locked edge, so there it counts as the smallest.
    fn detour(&self, city: u32) -> f64 {
        let next = self.tour.next(city);
        if self.is_locked(city, next) {
            return f64::NEG_INFINITY;
        }
        self.cost(city, next) - self.candidates.of(city)[0].0
    }

    #[inline]
    fn is_locked(&self, a: u32, b: u32) -> bool {
        self.costs.is_locked(a as usize, b as usize)
    }

    /// What it costs to go from `a` to `b`, or from `b` to `a` if not `forwards`.
    #[inline]
    fn cost_along(&self, a: u32, b: u32, forwards: bool) -> f64 {
        if C::SYMMETRIC || forwards {
            self.cost(a, b)
        } else {
            self.cost(b, a)
        }
    }

    #[inline]
    fn cost(&self, from: u32, to: u32) -> f64 {
        self.costs.cost(from as usize, to as usize)
    }

    #[inline]
    fn skew(&self, from: u32, to: u32) -> f64 {
        self.costs.skew(from as usize, to as usize)
    }
}

/// A random way to join the ends of the edges at `positions` to one tour, but not to the same one.
fn reconnect(positions: &[u32], random: &mut Random) -> Exchange {
    let mut ends: [u8; 2 * MAX_EDGES] = std::array::from_fn(|end| end as u8);
    let ends = &mut ends[..2 * positions.len()];
    let mut joined = [0; 2 * MAX_EDGES];
    let joined = &mut joined[..2 * positions.len()];
    // At least one in three tries succeeds, whatever the number of edges.
    loop {
        random.shuffle(ends);
        for pair in ends.chunks_exact(2) {
            joined[usize::from(pair[0])] = pair[1];
            joined[usize::from(pair[1])] = pair[0];
        }
        let exchange = Exchange::new(positions, joined);
        // End 2 * i was joined to end 2 * i + 1.
        let same = (0..).zip(&*joined).all(|(end, &other)| other == end ^ 1);
        if !same && exchange.makes_one_tour() {
            return exchange;
        }
    }
}
