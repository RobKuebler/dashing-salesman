//! Combines many different tours into better ones, if there is enough time (edge assembly
//! crossover, EAX, after Nagata and Kobayashi).
//!
//! Two tours of the same cities differ in some edges. Those split into loops that take turns between an
//! edge of the first and an edge of the second tour (AB-cycles in the papers). Exchanging the edges of one
//! loop keeps two edges at every city, but may leave several subtours, which are then merged. So a child
//! has nearly only edges that one of its parents has, and those are mostly good ones.

use std::cmp::Reverse;
use std::iter;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use crate::candidates::Candidates;
use crate::costs::Costs;
use crate::error::Error;
use crate::random::Random;
use crate::search::{Search, knob};
use crate::tour::Tour;
use crate::watch::{Limit, Watch};

/// With at least this much time per city, combining tours beats kicking a single one.
const TIME_PER_CITY: Duration = Duration::from_millis(3);
/// The same if one more thread kicks. It is the safety net: with little time, combining alone can miss the best route
/// between tiny clusters. At 0.07 ms the tours were longer than those of kicks alone (ticket 15).
const TIME_PER_CITY_WITH_KICKS: Duration = Duration::from_micros(400);
/// Above this, combining has not paid off: at 31,623 cities the tours were longer than those of several
/// threads, and nothing in between was measured (ticket 06).
const MOST_CITIES: usize = 10_000;
/// The same for matrices. At 2,000 cities with random costs, the tours were 2 to 6% longer, because the
/// time ran out before they had become alike (ticket 09).
const MOST_CITIES_OF_MATRICES: usize = 1_500;
/// Several threads combine coordinates up to this many cities (ticket 11). At 100,000, their tours were
/// longer than those of searching pieces.
const MOST_CITIES_ON_SEVERAL_THREADS: usize = 31_623;
/// Asymmetric instances need more time per city, because their local search does.
const TIME_PER_CITY_ASYMMETRIC: Duration = Duration::from_millis(5);
/// How long a population takes per tour and city until it stops getting better.
#[expect(dead_code)]
const TIME_PER_TOUR_AND_CITY: Duration = Duration::from_micros(50);
/// How many tours there should be, depending on the time. There are fewer if making them takes too long.
const FEWEST_TOURS: usize = 20;
const MOST_TOURS: usize = 300;

/// How many children a pair of tours gets. The best one replaces its first parent.
const CHILDREN: usize = 30;
/// A stage ends after this many generations in a row without a better tour, or after a tenth of its
/// generations if that is more.
const PATIENCE: usize = 50;

/// [`cross`] ends after this many tries in a row without a better tour.
const TRIES_TO_CROSS: usize = 2;

/// The search for a good [block](Stage::Blocks) ends after this many steps in a row without a better one.
const STEPS: usize = 20;
/// For how many steps at most a loop stays as it is after a change.
const LONGEST_REST: usize = 10;

/// Stands for no city and no end.
const NONE: u32 = u32::MAX;

/// The cities at its ends.
type Edge = [u32; 2];

/// Whether [`combine_tours`] is the better choice than one long search, for coordinates and symmetric
/// matrices.
pub(crate) fn pays_off<C: Costs>(costs: &C, limit: Limit, threads: usize) -> bool {
    let most = if costs.coordinates().is_none() {
        MOST_CITIES_OF_MATRICES
    } else if threads > 1 {
        MOST_CITIES_ON_SEVERAL_THREADS
    } else {
        MOST_CITIES
    };
    enough(costs, limit, TIME_PER_CITY, most)
}

/// Whether [`Search::kick_and_combine`] is the better choice for coordinates if [`combine_tours`] alone is not.
/// Needs more than one thread.
pub(crate) fn pays_off_with_kicks<C: Costs>(costs: &C, limit: Limit) -> bool {
    enough(costs, limit, TIME_PER_CITY_WITH_KICKS, MOST_CITIES)
}

/// The same as [`pays_off`] for [`combine_asymmetric_tours`].
pub(crate) fn pays_off_asymmetric<C: Costs>(costs: &C, limit: Limit) -> bool {
    enough(
        costs,
        limit,
        TIME_PER_CITY_ASYMMETRIC,
        MOST_CITIES_OF_MATRICES,
    )
}

fn enough<C: Costs>(costs: &C, limit: Limit, per_city: Duration, most: usize) -> bool {
    let Limit::Time { budget, .. } = limit else {
        return false;
    };
    let cities = costs.real_cities();
    (5..=most).contains(&cities) && budget >= per_city.saturating_mul(cities as u32)
}

/// Builds many different tours and combines them, again and again until the time is up. Returns the best
/// one, which is never worse than the tour `first`. Needs symmetric costs and at least 5
/// cities.
pub(crate) fn combine_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let new_tour = |watch: &mut Watch, random: &mut Random| {
        let order = random_order(costs, random);
        Ok(Search::improved(costs, candidates, order, watch)?.0.order())
    };
    combine(costs, candidates, first, new_tour, threads, watch, random)
}

/// The same for asymmetric costs. The local search sees the cities, and only the crossover their
/// [halves](Halves).
pub(crate) fn combine_asymmetric_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let halves = &Halves::new(costs);
    let new_tour = |watch: &mut Watch, random: &mut Random| {
        let order = random_order(costs, random);
        let (search, _) = Search::improved(costs, candidates, order, watch)?;
        Ok(halves.split(&search.order()))
    };
    let first = halves.split(&first);
    let best = combine(
        halves,
        &halves.candidates(candidates),
        first,
        new_tour,
        threads,
        watch,
        random,
    )?;
    Ok(halves.join(&best))
}

pub(crate) fn combine<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    new_tour: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    #[cfg(test)]
    {
        watch.combined_on = threads;
    }
    let mut best = Member::new(costs, first);
    while !watch.time_is_up_now()? {
        let mut members = different_tours(costs, best, &new_tour, threads, watch, random)?;
        let mut population = Population::new(costs, candidates, &mut members, threads);
        let say = |what: &str, watch: &Watch, members: &[Member]| {
            if std::env::var("DS_VERBOSE").is_ok() {
                let costs = members.iter().map(|member| member.cost);
                let (best, sum) = costs.fold((f64::INFINITY, 0.0), |(best, sum), cost| {
                    (best.min(cost), sum + cost)
                });
                let mean = sum / members.len() as f64;
                eprintln!(
                    "{what}: {:.2?}, {} tours, best {best:.0}, mean {mean:.0}",
                    watch.now(),
                    members.len()
                );
            }
        };
        say("made", watch, population.members);
        // First all loops that gain are exchanged at once, which is fast. When that slows down, one after the other,
        // which finds more.
        let sum = |members: &[Member]| members.iter().map(|member| member.cost).sum::<f64>();
        let mut joint = knob("DS_JOINT", 0.0) > 0.0;
        let mut first_gain = None;
        loop {
            say(
                if joint { "  joint" } else { "  all" },
                watch,
                population.members,
            );
            let before = sum(population.members);
            let changed = population.take_over_all(joint, watch, random)?;
            let gain = before - sum(population.members);
            if joint {
                joint = gain > knob("DS_SLOW", 0.25) * *first_gain.get_or_insert(gain);
            } else if !changed {
                break;
            }
            if watch.time_is_up_now()? {
                break;
            }
        }
        if !watch.time_is_up_now()? {
            population.counts = EdgeCounts::new(population.members);
        }
        for stage in [Stage::SingleLoops, Stage::Blocks] {
            population.evolve(stage, watch, random)?;
            say(&format!("{stage:?}"), watch, population.members);
        }
        best = members
            .into_iter()
            .min_by(|a, b| a.cost.total_cmp(&b.cost))
            .expect("there is at least the best tour so far");
        if knob("DS_ONCE", 0.0) > 0.0 {
            break;
        }
    }
    Ok(best.order())
}

/// Crosses a few tours that began as the same one, and returns the result. It is never worse than the best of them.
///
/// They were changed in different places, so most of their loops have nothing to do with each other. A child of
/// [`Population`] takes one of them, which is right for many tours that shall stay different. Here only the
/// best tour counts, so it takes every loop that makes it cheaper. That adds up what the tours gained.
pub(crate) fn cross<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    mut tours: Vec<Member>,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Member, Error> {
    tours.sort_by(|a, b| a.cost.total_cmp(&b.cost));
    let mut others = tours.into_iter();
    let mut best = others.next().expect("there is a tour to cross");
    let others: Vec<_> = others.collect();
    let mut crossover = Crossover::new(costs, candidates, best.cost);
    // The edges can be split into loops in many ways, so another try may find more.
    let mut tries = 0;
    while tries < TRIES_TO_CROSS {
        tries += 1;
        for other in &others {
            if watch.time_is_up_now()? {
                return Ok(best);
            }
            let before = best.cost;
            best = crossover.take_over(best, other, false, watch, random)?;
            if best.cost < before - crossover.tolerance {
                tries = 0;
            }
        }
    }
    Ok(best)
}

/// `first`, and tours that `new_tour` makes with the local search from random orders, in at most half of the
/// time that is left. From one start alone, the tours would have too many edges in common. A tour that is not
/// finished by then is dropped.
pub(crate) fn different_tours<C: Costs>(
    costs: &C,
    first: Member,
    new_tour: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<Member>, Error> {
    let mut members = vec![first];
    let limit = watch.limit;
    let Limit::Time { began, budget } = limit else {
        return Ok(members);
    };
    let left = budget.saturating_sub(watch.elapsed);
    watch.limit = Limit::Time {
        began,
        budget: watch.elapsed + left.mul_f64(knob("DS_MAKE", 0.5)),
    };
    let count = if knob("DS_MAKE", 0.0) > 0.0 {
        knob("DS_MOST", 300.0) as usize
    } else {
        planned_tours(left, costs.real_cities(), threads)
    };
    if threads == 1 {
        while members.len() < count {
            let order = new_tour(watch, random)?;
            if watch.time_is_up_now()? {
                break;
            }
            members.push(Member::new(costs, order));
        }
    } else {
        let (seed, half, stop) = (random.next(), watch.limit, watch.stop);
        let made = share_out(&mut vec![(); threads], count - 1, |(), number| {
            let watch = &mut Watch::new(half, stop);
            let order = new_tour(watch, &mut Random(seed.wrapping_add(number as u64)))?;
            // A tour that is not finished in time is dropped.
            Ok((!watch.time_is_up_now()?).then(|| Member::new(costs, order)))
        })?;
        members.extend(made.into_iter().map(|(_, member)| member));
    }
    watch.limit = limit;
    Ok(members)
}

/// How many tours there should be if this much time is left.
fn planned_tours(left: Duration, cities: usize, threads: usize) -> usize {
    tours_in(left, cities, threads).clamp(knob("DS_FEW", FEWEST_TOURS as f64) as usize, MOST_TOURS)
}

/// PROTOTYPE: whether there is time for the fewest tours that are worth combining.
pub(crate) fn time_for_tours(left: Duration, cities: usize, threads: usize) -> bool {
    tours_in(left, cities, threads) >= knob("DS_FEW", FEWEST_TOURS as f64) as usize
}

fn tours_in(left: Duration, cities: usize, threads: usize) -> usize {
    let mut per_tour = Duration::from_secs_f64(knob("DS_TOUR", 50.0) * 1e-6 * cities as f64);
    if threads > 1 {
        // The threads share the work. Above 10,000 cities a tour takes longer per city, so there are fewer.
        let longer = cities as f64 / MOST_CITIES as f64;
        per_tour = per_tour.mul_f64(longer.max(1.0) / threads as f64);
    }
    left.div_duration_f64(per_tour) as usize
}

/// Gives the jobs from 0 to `jobs` to the workers, one thread each, always the next one to whoever is free.
/// The first worker runs on this thread, so there is always one, even if the system has no more threads.
/// A worker that gets `None` stops. Returns the results in the order of the jobs, with their numbers.
fn share_out<W: Send, T: Send>(
    workers: &mut [W],
    jobs: usize,
    work: impl Fn(&mut W, usize) -> Result<Option<T>, Error> + Sync,
) -> Result<Vec<(usize, T)>, Error> {
    let next = AtomicUsize::new(0);
    let run = &|worker: &mut W| {
        let mut done = Vec::new();
        loop {
            let job = next.fetch_add(1, Ordering::Relaxed);
            if job >= jobs {
                return Ok(done);
            }
            match work(worker, job)? {
                Some(result) => done.push((job, result)),
                None => return Ok(done),
            }
        }
    };
    let (first, others) = (workers.split_first_mut()).expect("there is at least one worker");
    let done: Result<Vec<_>, Error> = thread::scope(|scope| {
        let threads: Vec<_> = (others.iter_mut())
            .filter_map(|worker| {
                let thread = thread::Builder::new();
                thread.spawn_scoped(scope, move || run(worker)).ok()
            })
            .collect();
        let first = run(first);
        let others = (threads.into_iter()).map(|thread| thread.join().expect("no worker panics"));
        iter::once(first).chain(others).collect()
    });
    let mut done: Vec<_> = done?.into_iter().flatten().collect();
    done.sort_unstable_by_key(|&(job, _)| job);
    Ok(done)
}

/// All cities in a random order, but with the locked edge.
pub(crate) fn random_order<C: Costs>(costs: &C, random: &mut Random) -> Vec<usize> {
    let mut order: Vec<_> = (0..costs.cities()).collect();
    random.shuffle(&mut order);
    if let Some([from, to]) = costs.locked_edge() {
        order.retain(|&city| city != to);
        let place = order.iter().position(|&city| city == from);
        order.insert(place.expect("an order visits every city") + 1, to);
    }
    order
}

/// An asymmetric instance as a symmetric one with twice as many cities. Each city becomes two halves, one that
/// tours leave and one that they enter, with a locked edge between them. Arcs lead from a leaving to an entering
/// half. So every exchange that keeps the locked edges also keeps the direction of all arcs, and crossover
/// needs to know nothing about directions.
///
/// City `i` leaves from half `i`, and is entered at half `cities + i`.
///
/// Only for crossover. The search would ask for [`locked_edge`](Costs::locked_edge), which can only name one, and
/// not get any.
pub(crate) struct Halves<'a, C> {
    costs: &'a C,
    cities: usize,
}

impl<'a, C: Costs> Halves<'a, C> {
    pub(crate) fn new(costs: &'a C) -> Self {
        Self {
            costs,
            cities: costs.cities(),
        }
    }

    pub(crate) fn candidates(&self, candidates: &Candidates) -> Candidates {
        candidates.of_halves(self.costs, self)
    }

    /// The tour through the halves for a tour through the cities.
    pub(crate) fn split(&self, order: &[usize]) -> Vec<usize> {
        let halves = order.iter().flat_map(|&city| [city + self.cities, city]);
        halves.collect()
    }

    /// The tour through the cities again, in the direction that it has to go.
    pub(crate) fn join(&self, halves: &[usize]) -> Vec<usize> {
        let place = halves.iter().position(|&half| half == 0);
        let next = (place.expect("an order visits every half") + 1) % halves.len();
        let backwards = halves[next] == self.cities;
        let leaving = halves.iter().copied().filter(|&half| half < self.cities);
        let mut order: Vec<_> = leaving.collect();
        if backwards {
            order.reverse();
        }
        order
    }

    /// The arc between a leaving and an entering half.
    #[inline]
    fn arc(&self, a: usize, b: usize) -> [usize; 2] {
        debug_assert!((a < self.cities) != (b < self.cities));
        [a.min(b), a.max(b) - self.cities]
    }
}

impl<C: Costs> Costs for Halves<'_, C> {
    type Rounding = C::Rounding;

    const SYMMETRIC: bool = true;

    fn cities(&self) -> usize {
        2 * self.cities
    }

    /// Counts each city once.
    fn real_cities(&self) -> usize {
        self.costs.real_cities()
    }

    #[inline]
    fn cost(&self, a: usize, b: usize) -> f64 {
        let [from, to] = self.arc(a, b);
        self.costs.cost(from, to) + self.costs.skew(from, to)
    }

    #[inline]
    fn cost_without_prices(&self, a: usize, b: usize) -> f64 {
        let [from, to] = self.arc(a, b);
        self.costs.cost_without_prices(from, to) + self.costs.skew(from, to)
    }

    fn largest(&self) -> f64 {
        self.costs.largest()
    }

    #[inline]
    fn is_locked(&self, a: usize, b: usize) -> bool {
        if a.abs_diff(b) == self.cities {
            return true;
        }
        let locked = self.costs.locked_edge();
        locked.is_some_and(|edge| (a < self.cities) != (b < self.cities) && edge == self.arc(a, b))
    }
}

/// One tour of the population.
pub(crate) struct Member {
    pub(crate) tour: Tour,
    /// Without prices and the locked edge, and apart from rounding errors.
    pub(crate) cost: f64,
}

impl Member {
    pub(crate) fn new<C: Costs>(costs: &C, order: Vec<usize>) -> Self {
        let tour = Tour::new(order.into_iter().map(|city| city as u32).collect());
        let cost = cost_of(costs, &tour);
        Self { tour, cost }
    }

    pub(crate) fn order(&self) -> Vec<usize> {
        self.tour
            .order()
            .iter()
            .map(|&city| city as usize)
            .collect()
    }

    fn has(&self, [a, b]: Edge) -> bool {
        self.tour.next(a) == b || self.tour.next(b) == a
    }

    fn edges(&self) -> impl Iterator<Item = Edge> {
        let order = self.tour.order();
        let after = order[1..].iter().chain(&order[..1]);
        order.iter().zip(after).map(|(&a, &b)| [a, b])
    }

    /// Where an edge of the tour begins.
    fn position(&self, [a, b]: Edge) -> u32 {
        self.tour
            .position(if self.tour.next(a) == b { a } else { b })
    }
}

fn cost_of<C: Costs>(costs: &C, tour: &Tour) -> f64 {
    let cost = |&city: &u32| {
        let [from, to] = [city, tour.next(city)].map(|city| city as usize);
        if costs.is_locked(from, to) {
            return 0.0;
        }
        costs.cost_without_prices(from, to)
    };
    tour.order().iter().map(cost).sum()
}

/// What a child exchanges in its first parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Stage {
    /// One loop. Quick, and keeps the tours different for long.
    SingleLoops,
    /// A loop and some of those that it [meets](Contacts), chosen so that few cities have edges of different
    /// parents. That leaves few subtours. Finds tours that take several exchanges at once, when single
    /// loops no longer help.
    Blocks,
}

/// What a child changes in its first parent. No edge is in both lists.
struct Child {
    /// With prices, but they cancel out: every city keeps two edges.
    gain: f64,
    removed: Vec<Edge>,
    added: Vec<Edge>,
}

/// Tours that get combined with each other.
pub(crate) struct Population<'a, C> {
    members: &'a mut Vec<Member>,
    counts: EdgeCounts,
    /// One per thread.
    crossovers: Vec<Crossover<'a, C>>,
}

impl<'a, C: Costs> Population<'a, C> {
    pub(crate) fn new(
        costs: &'a C,
        candidates: &'a Candidates,
        members: &'a mut Vec<Member>,
        threads: usize,
    ) -> Self {
        Self {
            counts: EdgeCounts::new(members),
            crossovers: (0..threads)
                .map(|_| Crossover::new(costs, candidates, members[0].cost))
                .collect(),
            members,
        }
    }

    /// Makes one generation after the other, until the tours no longer get better or are all the same, or
    /// the time is up.
    pub(crate) fn evolve(
        &mut self,
        stage: Stage,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<(), Error> {
        let (mut best, mut last_gain) = (f64::INFINITY, 0);
        for generation in 0.. {
            if generation - last_gain > PATIENCE.max(generation / 10)
                || !self.next_generation(stage, watch, random)?
            {
                break;
            }
            let costs = self.members.iter().map(|member| member.cost);
            let cost = costs.fold(f64::INFINITY, f64::min);
            if cost < best - self.crossovers[0].tolerance {
                (best, last_gain) = (cost, generation);
            }
        }
        Ok(())
    }

    /// PROTOTYPE: every tour takes over all loops from a random other one that make it cheaper. Returns `false` if
    /// none did.
    fn take_over_all(
        &mut self,
        joint: bool,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<bool, Error> {
        random.shuffle(self.members);
        let (seed, members) = (random.next(), &*self.members);
        let (limit, stop) = (watch.limit, watch.stop);
        let born = share_out(&mut self.crossovers, members.len(), |crossover, i| {
            let watch = &mut Watch::new(limit, stop);
            if watch.time_is_up_now()? {
                return Ok(None);
            }
            let random = &mut Random(seed.wrapping_add(i as u64));
            let first = Member {
                tour: Tour::new(members[i].tour.order().to_vec()),
                cost: members[i].cost,
            };
            let second = &members[(i + 1) % members.len()];
            Ok(Some(
                crossover.take_over(first, second, joint, watch, random)?,
            ))
        })?;
        let mut changed = false;
        for (i, member) in born {
            changed |= member.cost < self.members[i].cost;
            self.members[i] = member;
        }
        Ok(changed)
    }

    /// Combines every tour with a random other one. Returns `false` if there is nothing left to combine, or
    /// no time.
    fn next_generation(
        &mut self,
        stage: Stage,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<bool, Error> {
        random.shuffle(self.members);
        if self.crossovers.len() > 1 {
            return self.next_generation_on_threads(stage, watch, random);
        }
        let crossover = &mut self.crossovers[0];
        let mut differ = false;
        for i in 0..self.members.len() {
            if watch.time_is_up_now()? {
                return Ok(false);
            }
            let parents = [i, (i + 1) % self.members.len()].map(|i| &self.members[i]);
            let loops = crossover.loops(parents, random);
            differ |= !loops.is_empty();
            let child =
                crossover.best_child(parents, &loops, &self.counts, stage, watch, random)?;
            if let Some(child) = child {
                self.counts.update(&child);
                self.members[i] = crossover.born(&self.members[i], &child);
            }
        }
        Ok(differ)
    }

    /// The same on several threads. All pairs see the tours and edge counts from the start of the
    /// generation, and the children take their places at its end.
    fn next_generation_on_threads(
        &mut self,
        stage: Stage,
        watch: &Watch,
        random: &mut Random,
    ) -> Result<bool, Error> {
        let seed = random.next();
        let (members, counts) = (&*self.members, &self.counts);
        let (limit, stop) = (watch.limit, watch.stop);
        let pairs = share_out(&mut self.crossovers, members.len(), |crossover, i| {
            let watch = &mut Watch::new(limit, stop);
            if watch.time_is_up_now()? {
                return Ok(None);
            }
            let random = &mut Random(seed.wrapping_add(i as u64));
            let parents = [&members[i], &members[(i + 1) % members.len()]];
            let loops = crossover.loops(parents, random);
            let child = crossover.best_child(parents, &loops, counts, stage, watch, random)?;
            let born = child.map(|child| (crossover.born(parents[0], &child), child));
            Ok(Some((!loops.is_empty(), born)))
        })?;
        let in_time = pairs.len() == self.members.len();
        let mut differ = false;
        for (i, (parents_differ, born)) in pairs {
            differ |= parents_differ;
            if let Some((member, child)) = born {
                self.counts.update(&child);
                self.members[i] = member;
            }
        }
        Ok(in_time && differ)
    }
}

/// How many tours of the population have each edge.
struct EdgeCounts {
    /// For each city, the ends of its edges with a higher number, and how many tours have them.
    of: Vec<Vec<(u32, u32)>>,
    /// What an edge adds to the entropy of the population, by the number of tours that have it.
    entropy: Vec<f64>,
}

impl EdgeCounts {
    fn new(members: &[Member]) -> Self {
        let share = |count: usize| count as f64 / members.len() as f64;
        let entropy = |share: f64| {
            if share > 0.0 {
                -share * share.ln()
            } else {
                0.0
            }
        };
        let mut counts = Self {
            of: vec![Vec::new(); members[0].tour.order().len()],
            entropy: (0..=members.len())
                .map(|count| entropy(share(count)))
                .collect(),
        };
        for edge in members.iter().flat_map(Member::edges) {
            counts.add(edge);
        }
        counts
    }

    fn get(&self, [a, b]: Edge) -> usize {
        let edges = &self.of[a.min(b) as usize];
        let found = edges.iter().find(|edge| edge.0 == a.max(b));
        found.map_or(0, |edge| edge.1 as usize)
    }

    fn add(&mut self, [a, b]: Edge) {
        let edges = &mut self.of[a.min(b) as usize];
        match edges.iter_mut().find(|edge| edge.0 == a.max(b)) {
            Some(edge) => edge.1 += 1,
            None => edges.push((a.max(b), 1)),
        }
    }

    fn remove(&mut self, [a, b]: Edge) {
        let edges = &mut self.of[a.min(b) as usize];
        let place = edges.iter().position(|edge| edge.0 == a.max(b));
        let place = place.expect("a tour of the population has the edge");
        edges[place].1 -= 1;
        if edges[place].1 == 0 {
            edges.swap_remove(place);
        }
    }

    /// For a child that takes the place of its first parent.
    fn update(&mut self, child: &Child) {
        for &edge in &child.removed {
            self.remove(edge);
        }
        for &edge in &child.added {
            self.add(edge);
        }
    }

    /// How much cheaper the child is for each bit of variety that the population loses with it. If it loses
    /// none, the gain counts most.
    fn value(&self, child: &Child) -> f64 {
        let lost = |edge: &Edge, more: bool| {
            let count = self.get(*edge);
            let after = if more { count + 1 } else { count - 1 };
            self.entropy[count] - self.entropy[after]
        };
        let removed = child.removed.iter().map(|edge| lost(edge, false));
        let added = child.added.iter().map(|edge| lost(edge, true));
        child.gain / removed.chain(added).sum::<f64>().max(1e-9)
    }
}

/// The closed walk along the edges of a loop. It begins with an edge of the first parent, and then takes
/// turns.
type Loop = Vec<u32>;

/// A part of the first parent after an exchange that does not hang together with the rest.
struct Subtour {
    cities: usize,
    /// One of its cities.
    city: u32,
}

/// Makes children. Holds the memory for one pair of parents, because there are very many pairs.
struct Crossover<'a, C> {
    costs: &'a C,
    candidates: &'a Candidates,
    /// A child has to gain more than this, so that rounding errors never look like a gain.
    tolerance: f64,
    /// The neighbours of each city in the first parent. They change while a child is built, and then change
    /// back. Only [`born`](Self::born) leaves them changed, as the last step for a pair.
    neighbours: Vec<[u32; 2]>,
    /// The other ends of each city's edges that only the first or only the second parent has, and that are
    /// not in a loop yet.
    open: [Vec<[u32; 2]>; 2],
    /// Where each city is in the walk that looks for loops: at an even place, which the walk leaves over an
    /// edge of the first parent, and at an odd one.
    places: Vec<[u32; 2]>,
    /// The ends at each city that wait for a new edge.
    ends: Vec<[u32; 2]>,
    /// Where the edges begin that the last exchange took out of the first parent, in ascending order.
    cuts: Vec<u32>,
    /// The subtour that the stretch behind each cut now belongs to.
    subtour_behind: Vec<usize>,
    subtours: Vec<Subtour>,
}

impl<'a, C: Costs> Crossover<'a, C> {
    /// Tours cost about `cost`.
    fn new(costs: &'a C, candidates: &'a Candidates, cost: f64) -> Self {
        let cities = costs.cities();
        let none = || vec![[NONE; 2]; cities];
        Self {
            costs,
            candidates,
            tolerance: (1e-7 * cost / cities as f64).max(1e-12 * costs.largest()),
            neighbours: none(),
            open: [none(), none()],
            places: none(),
            ends: none(),
            cuts: Vec::new(),
            subtour_behind: Vec::new(),
            subtours: Vec::new(),
        }
    }

    fn cost(&self, a: u32, b: u32) -> f64 {
        self.costs.cost(a as usize, b as usize)
    }

    fn is_locked(&self, a: u32, b: u32) -> bool {
        self.costs.is_locked(a as usize, b as usize)
    }

    /// Splits the edges that only one parent has into loops, at random.
    fn loops(&mut self, parents: [&Member; 2], random: &mut Random) -> Vec<Loop> {
        let [first, second] = parents;
        let mut starts = Vec::new();
        for (open, parent, other) in [(0, first, second), (1, second, first)] {
            for [a, b] in parent.edges().filter(|&edge| !other.has(edge)) {
                replace(&mut self.open[open], a, NONE, b);
                replace(&mut self.open[open], b, NONE, a);
                if open == 0 {
                    starts.push(a);
                }
            }
        }
        random.shuffle(&mut starts);
        let mut loops = Vec::new();
        for start in starts {
            while self.open[0][start as usize] != [NONE; 2] {
                self.walk(start, &mut loops, random);
            }
        }
        loops
    }

    /// Walks from `start` until it is back there and no edge is left over, and adds the loops on the way. At
    /// every city, as many edges of the first parent are open as of the second one. So the walk can only end
    /// where it began.
    fn walk(&mut self, start: u32, loops: &mut Vec<Loop>, random: &mut Random) {
        let mut walk = vec![start];
        self.places[start as usize][0] = 0;
        while let Some(&city) = walk.last() {
            // The walk leaves over an edge of the first parent if it took an even number of steps.
            let open = &mut self.open[(walk.len() - 1) % 2];
            let next = match open[city as usize] {
                [NONE, next] | [next, NONE] => next,
                both => both[random.below(2)],
            };
            replace(open, city, next, NONE);
            replace(open, next, city, NONE);
            let parity = walk.len() % 2;
            let place = self.places[next as usize][parity];
            if place == NONE {
                self.places[next as usize][parity] = walk.len() as u32;
                walk.push(next);
                continue;
            }
            // It came here before over an edge of the same parent. So the steps since then take turns all
            // the way around, and are a loop.
            let mut found = walk.split_off(place as usize);
            for (steps, &city) in found.iter().enumerate() {
                self.places[city as usize][(place as usize + steps) % 2] = NONE;
            }
            if parity == 1 {
                found.rotate_left(1);
            }
            loops.push(found);
            if place > 0 {
                self.places[next as usize][parity] = place;
                walk.push(next);
            }
        }
    }

    /// Makes `parent` the tour that the next children change.
    fn start_from(&mut self, parent: &Member) {
        for &city in parent.tour.order() {
            self.neighbours[city as usize] = [parent.tour.prev(city), parent.tour.next(city)];
        }
    }

    /// Some children of the parents that the loops come from. All of them are cheaper than the first parent.
    /// Blocks that only copy the second one are left out.
    fn children(
        &mut self,
        [first, second]: [&Member; 2],
        loops: &[Loop],
        stage: Stage,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<Child>, Error> {
        if loops.is_empty() {
            return Ok(Vec::new());
        }
        self.start_from(first);
        let mut middles: Vec<_> = (0..loops.len()).collect();
        random.shuffle(&mut middles);
        let contacts = match stage {
            Stage::SingleLoops => None,
            Stage::Blocks => {
                // The largest ones first, as in the paper. The random order only decides between equal ones.
                middles.sort_by_key(|&number| Reverse(loops[number].len()));
                Some(Contacts::new([first, second], loops))
            }
        };
        let differ = loops.iter().map(Vec::len).sum();
        let mut children = Vec::new();
        for &middle in middles.iter().take(CHILDREN) {
            if watch.time_is_up()? {
                break;
            }
            let Some(contacts) = &contacts else {
                children.extend(self.child(first, loops, &[middle]));
                continue;
            };
            let block = contacts.block(loops, middle, watch, random)?;
            let exchanged = block.iter().map(|&number| loops[number].len()).sum();
            let child = self.child(first, loops, &block).filter(|child| {
                let dearer = first.cost - child.gain - second.cost;
                !is_copy(dearer, exchanged, differ, self.tolerance)
            });
            children.extend(child);
        }
        Ok(children)
    }

    /// The first tour after taking over every loop from the second one that makes it cheaper.
    fn take_over(
        &mut self,
        mut first: Member,
        second: &Member,
        joint: bool,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Member, Error> {
        let loops = self.loops([&first, second], random);
        self.start_from(&first);
        if joint {
            let gains = |found: &Loop| {
                let gain = |i: usize| {
                    let [a, b, c] = [i, i + 1, (i + 2) % found.len()].map(|i| found[i]);
                    self.cost(a, b) - self.cost(b, c)
                };
                (0..found.len()).step_by(2).map(gain).sum::<f64>() > self.tolerance
            };
            let chosen: Vec<_> = (0..loops.len())
                .filter(|&number| gains(&loops[number]))
                .collect();
            if chosen.is_empty() {
                return Ok(first);
            }
            return Ok(match self.child(&first, &loops, &chosen) {
                Some(child) => self.born(&first, &child),
                None => first,
            });
        }
        for number in 0..loops.len() {
            if watch.time_is_up()? {
                break;
            }
            // Merging the subtours of an earlier loop may have changed edges of this one.
            let found = &loops[number];
            let fits = (0..found.len())
                .all(|i| first.has([found[i], found[(i + 1) % found.len()]]) == (i % 2 == 0));
            if !fits {
                continue;
            }
            if let Some(child) = self.child(&first, &loops, &[number]) {
                first = self.born(&first, &child);
            }
        }
        Ok(first)
    }

    /// The child that is cheapest for the variety it costs, if there is one.
    fn best_child(
        &mut self,
        parents: [&Member; 2],
        loops: &[Loop],
        counts: &EdgeCounts,
        stage: Stage,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Option<Child>, Error> {
        let children = self.children(parents, loops, stage, watch, random)?;
        let valued = children
            .into_iter()
            .map(|child| (counts.value(&child), child));
        Ok(valued
            .max_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, child)| child))
    }

    /// Exchanges the edges of the chosen loops in the first parent. Returns how many subtours that leaves,
    /// and remembers them.
    ///
    /// This only looks at the stretches between the cuts, so it does not depend on the number of cities.
    fn exchange(&mut self, parent: &Member, loops: &[Loop], chosen: &[usize]) -> usize {
        self.cuts.clear();
        for &number in chosen {
            let edges = loops[number].chunks_exact(2);
            self.cuts
                .extend(edges.map(|edge| parent.position([edge[0], edge[1]])));
        }
        self.cuts.sort_unstable();
        let cuts = self.cuts.len();
        // Cut `i` lies between the ends `2 * i` and `2 * i + 1`. A city that loses both edges is at two ends.
        // Which of them gets which new edge makes no difference.
        let cities = self.costs.cities() as u32;
        let city_at = |end: usize| {
            let position = self.cuts[end / 2] + (end % 2) as u32;
            parent
                .tour
                .city_at(if position == cities { 0 } else { position })
        };
        for end in 0..2 * cuts {
            replace(&mut self.ends, city_at(end), NONE, end as u32);
        }
        let mut joined = vec![0; 2 * cuts];
        for &number in chosen {
            let found = &loops[number];
            for i in (1..found.len()).step_by(2) {
                let [a, b] = [found[i], found[(i + 1) % found.len()]].map(|city| {
                    let ends = &mut self.ends[city as usize];
                    let end = ends.iter_mut().find(|end| **end != NONE);
                    std::mem::replace(end.expect("the city lost an edge"), NONE) as usize
                });
                (joined[a], joined[b]) = (b, a);
            }
        }

        self.subtour_behind.clear();
        self.subtour_behind.resize(cuts, usize::MAX);
        self.subtours.clear();
        for begin in 0..cuts {
            if self.subtour_behind[begin] != usize::MAX {
                continue;
            }
            // The stretch behind cut `i` leads from end `2 * i + 1` to the end after it.
            let first = 2 * begin + 1;
            let mut end = first;
            let mut size = 0;
            loop {
                let (cut, across) = if end % 2 == 1 {
                    (end / 2, (end + 1) % (2 * cuts))
                } else {
                    let cut = (end / 2 + cuts - 1) % cuts;
                    (cut, 2 * cut + 1)
                };
                self.subtour_behind[cut] = self.subtours.len();
                let [from, to] = [cut, (cut + 1) % cuts].map(|cut| self.cuts[cut]);
                size += if to > from {
                    to - from
                } else {
                    to + cities - from
                };
                end = joined[across];
                if end == first {
                    break;
                }
            }
            self.subtours.push(Subtour {
                cities: size as usize,
                city: city_at(first),
            });
        }
        self.subtours.len()
    }

    /// The first parent with the edges of the chosen loops exchanged and all subtours merged, if that makes
    /// it cheaper.
    fn child(&mut self, parent: &Member, loops: &[Loop], chosen: &[usize]) -> Option<Child> {
        let mut child = Child {
            gain: 0.0,
            removed: Vec::new(),
            added: Vec::new(),
        };
        for &number in chosen {
            let found = &loops[number];
            for i in (0..found.len()).step_by(2) {
                let [a, b, c] = [i, i + 1, (i + 2) % found.len()].map(|i| found[i]);
                child.gain += self.cost(a, b) - self.cost(b, c);
                child.removed.push([a, b]);
                child.added.push([b, c]);
            }
        }
        // Merging almost never makes a tour cheaper, so what gains nothing before that is given up at once.
        // The papers do not do this.
        if child.gain <= self.tolerance {
            return None;
        }
        if self.exchange(parent, loops, chosen) > 1 {
            let exchanged = child.removed.len();
            rewire(&mut self.neighbours, &child.removed, &child.added);
            let merged = self.merge(parent, &mut child);
            // One merge after the other, because they can remove what an earlier one added.
            for i in (exchanged..child.removed.len()).step_by(2).rev() {
                let [removed, added] = [&child.removed, &child.added].map(|edges| &edges[i..i + 2]);
                rewire(&mut self.neighbours, added, removed);
            }
            let [removed, added] = [&child.removed, &child.added].map(|edges| &edges[..exchanged]);
            rewire(&mut self.neighbours, added, removed);
            if !merged {
                return None;
            }
            child.cancel_out();
        }
        Some(child)
    }

    /// Merges the subtours of the last exchange, always the smallest one with the cheapest way to another one.
    /// Returns `false` if the child then is no longer cheaper than its parent, or if a subtour has only
    /// itself around.
    fn merge(&mut self, parent: &Member, child: &mut Child) -> bool {
        // The subtour that each one is part of by now, and those that are left.
        let mut merged_into: Vec<_> = (0..self.subtours.len()).collect();
        let mut left = merged_into.clone();
        while left.len() > 1 {
            let size = |&place: &usize| self.subtours[left[place]].cities;
            let smallest = (0..left.len()).min_by_key(size).expect("there are some");
            let smallest = left.swap_remove(smallest);
            let Some((loss, [a, b, c, d])) = self.cheapest_merge(parent, smallest, &merged_into)
            else {
                return false;
            };
            child.gain -= loss;
            if child.gain <= self.tolerance {
                return false;
            }
            let (removed, added) = ([[a, b], [c, d]], [[a, c], [b, d]]);
            rewire(&mut self.neighbours, &removed, &added);
            child.removed.extend(removed);
            child.added.extend(added);
            let into = merged_into[self.subtour_of(parent, c)];
            for subtour in merged_into
                .iter_mut()
                .filter(|subtour| **subtour == smallest)
            {
                *subtour = into;
            }
            self.subtours[into].cities += self.subtours[smallest].cities;
        }
        true
    }

    /// The cheapest way to join a subtour to another one: what it costs, and the cities `[a, b, c, d]` whose
    /// edges `ab` and `cd` become `ac` and `bd`. `c` is a candidate of `a`.
    fn cheapest_merge(
        &self,
        parent: &Member,
        subtour: usize,
        merged_into: &[usize],
    ) -> Option<(f64, [u32; 4])> {
        let mut cheapest: Option<(f64, [u32; 4])> = None;
        let start = self.subtours[subtour].city;
        for a in walk_along(&self.neighbours, start) {
            for &(joins, c) in self.candidates.of(a) {
                if merged_into[self.subtour_of(parent, c)] == subtour {
                    continue;
                }
                // Both parents have the locked edge, so only a merge could take it out.
                for b in self.neighbours[a as usize] {
                    if self.is_locked(a, b) {
                        continue;
                    }
                    for d in self.neighbours[c as usize] {
                        if self.is_locked(c, d) {
                            continue;
                        }
                        let loss = joins + self.cost(b, d) - self.cost(a, b) - self.cost(c, d);
                        if cheapest.is_none_or(|cheapest| loss < cheapest.0) {
                            cheapest = Some((loss, [a, b, c, d]));
                        }
                    }
                }
            }
        }
        cheapest
    }

    /// The subtour that a city belonged to right after the last exchange.
    fn subtour_of(&self, parent: &Member, city: u32) -> usize {
        let position = parent.tour.position(city);
        let cuts_before = self.cuts.partition_point(|&cut| cut < position);
        self.subtour_behind[(cuts_before + self.cuts.len() - 1) % self.cuts.len()]
    }

    /// The tour of a child. Needs the neighbours in its first parent, and turns them into those of the child.
    fn born(&mut self, parent: &Member, child: &Child) -> Member {
        rewire(&mut self.neighbours, &child.removed, &child.added);
        let order: Vec<_> = walk_along(&self.neighbours, 0).collect();
        assert_eq!(order.len(), self.costs.cities(), "a child has subtours");
        let member = Member {
            tour: Tour::new(order),
            cost: parent.cost - child.gain,
        };
        debug_assert!(
            (member.cost - cost_of(self.costs, &member.tour)).abs()
                <= self.tolerance + 1e-9 * parent.cost,
            "the gain of a child is wrong"
        );
        member
    }
}

impl Child {
    /// Drops the edges that were both removed and added.
    fn cancel_out(&mut self) {
        let sorted = |&[a, b]: &Edge| [a.min(b), a.max(b)];
        let removed = self.removed.iter().map(|edge| (sorted(edge), -1));
        let added = self.added.iter().map(|edge| (sorted(edge), 1));
        let mut all: Vec<_> = removed.chain(added).collect();
        all.sort_unstable();
        self.removed.clear();
        self.added.clear();
        for same in all.chunk_by(|a, b| a.0 == b.0) {
            match same.iter().map(|edge| edge.1).sum() {
                0 => {}
                -1 => self.removed.push(same[0].0),
                1 => self.added.push(same[0].0),
                _ => unreachable!("a tour has each edge at most once"),
            }
        }
    }
}

/// Whether a child is only a copy of its second parent: it costs the same, and took over at least half of the
/// edges in which the parents differ. The authors' program (GA-EAX) judges it like this too. `dearer` is how
/// much more it costs than the second parent.
pub(crate) fn is_copy(dearer: f64, exchanged: usize, differ: usize, tolerance: f64) -> bool {
    2 * exchanged >= differ && dearer.abs() <= tolerance
}

/// Where loops meet: at the cities where an edge of one loop is next to an edge of another one. An edge that
/// both parents have counts as part of a loop at one end of its stretch of such edges, because it does not
/// matter which parent it comes from.
///
/// If a child takes only one of two loops that meet, it has edges of different parents there. Every subtour
/// has at least two such cities, so few of them mean few subtours.
pub(crate) struct Contacts {
    /// At how many cities each loop meets others.
    pub(crate) total: Vec<i32>,
    /// The loops that each one meets, and at how many cities.
    pub(crate) by_loop: Vec<Vec<(usize, i32)>>,
}

impl Contacts {
    pub(crate) fn new([first, second]: [&Member; 2], loops: &[Loop]) -> Self {
        // The loops that the two edges of each city in the first parent belong to.
        let mut loops_at = vec![[NONE; 2]; first.tour.order().len()];
        for (number, found) in loops.iter().enumerate() {
            for &city in found {
                replace(&mut loops_at, city, NONE, number as u32);
            }
        }
        for start in 0..loops_at.len() as u32 {
            let [number, NONE] = loops_at[start as usize] else {
                continue;
            };
            if number == NONE {
                continue;
            }
            // Both parents have the other edge. It goes to this loop, with all that follow up to the next one.
            let next = first.tour.next(start);
            let forward = second.has([start, next]);
            let step = |city| {
                if forward {
                    first.tour.next(city)
                } else {
                    first.tour.prev(city)
                }
            };
            loops_at[start as usize][1] = number;
            let mut city = step(start);
            while loops_at[city as usize][0] == NONE {
                loops_at[city as usize] = [number; 2];
                city = step(city);
            }
            loops_at[city as usize][1] = number;
        }
        let mut contacts = Self {
            total: vec![0; loops.len()],
            by_loop: vec![Vec::new(); loops.len()],
        };
        for [a, b] in loops_at.into_iter().filter(|[a, b]| a != b) {
            for [a, b] in [[a, b], [b, a]].map(|pair| pair.map(|number| number as usize)) {
                contacts.total[a] += 1;
                match contacts.by_loop[a].iter_mut().find(|other| other.0 == b) {
                    Some(other) => other.1 += 1,
                    None => contacts.by_loop[a].push((b, 1)),
                }
            }
        }
        contacts
    }

    /// The loop `middle` and a random half of the shorter ones that it meets. Then a tabu search adds or drops
    /// single ones, to leave as few cities with edges of different parents as it can, but not 0: that would
    /// be the whole second parent.
    pub(crate) fn block(
        &self,
        loops: &[Loop],
        middle: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        let mut block = Block::new(self);
        block.toggle(middle);
        for &(number, _) in &self.by_loop[middle] {
            if loops[number].len() < loops[middle].len() && random.below(2) == 0 {
                block.toggle(number);
            }
        }
        let mut best = (block.mixed, block.chosen.clone());
        // Any other block is better than the whole second parent. If there is none, `is_copy` drops the child.
        if best.0 == 0 {
            best.0 = i32::MAX;
        }
        // The step after which each loop may change again.
        let mut rests_until = vec![0; loops.len()];
        let (mut step, mut last_gain) = (0, 0);
        while step - last_gain < STEPS && !watch.time_is_up_now()? {
            step += 1;
            let options = (0..loops.len())
                .filter(|&number| {
                    number != middle && (block.chosen[number] || block.near[number] > 0)
                })
                .map(|number| (block.mixed + block.change(number), number))
                // A loop does not have to rest if the change leads to the best block so far.
                .filter(|&(mixed, number)| {
                    mixed != 0 && (rests_until[number] < step || mixed < best.0)
                });
            let Some((_, number)) = options.min() else {
                continue;
            };
            block.toggle(number);
            rests_until[number] = step + 1 + random.below(LONGEST_REST);
            if block.mixed < best.0 {
                best = (block.mixed, block.chosen.clone());
                last_gain = step;
            }
        }
        let chosen: Vec<_> = (0..loops.len()).filter(|&number| best.1[number]).collect();
        debug_assert!(
            {
                let meets = chosen.iter().flat_map(|&number| &self.by_loop[number]);
                let inside: i32 = meets
                    .filter(|other| best.1[other.0])
                    .map(|other| other.1)
                    .sum();
                let total: i32 = chosen.iter().map(|&number| self.total[number]).sum();
                best.0 == total - inside || best.0 == i32::MAX && total == inside
            },
            "the cities with edges of different parents are counted wrong"
        );
        Ok(chosen)
    }
}

/// Loops chosen for a child.
struct Block<'a> {
    contacts: &'a Contacts,
    chosen: Vec<bool>,
    /// At how many cities each loop meets chosen ones.
    near: Vec<i32>,
    /// How many cities have edges of different parents.
    mixed: i32,
}

impl<'a> Block<'a> {
    fn new(contacts: &'a Contacts) -> Self {
        let loops = contacts.total.len();
        Self {
            contacts,
            chosen: vec![false; loops],
            near: vec![0; loops],
            mixed: 0,
        }
    }

    /// How many more cities have edges of different parents once the loop is added or dropped.
    fn change(&self, number: usize) -> i32 {
        let more = self.contacts.total[number] - 2 * self.near[number];
        if self.chosen[number] { -more } else { more }
    }

    fn toggle(&mut self, number: usize) {
        self.mixed += self.change(number);
        self.chosen[number] = !self.chosen[number];
        for &(other, cities) in &self.contacts.by_loop[number] {
            self.near[other] += if self.chosen[number] { cities } else { -cities };
        }
    }
}

/// The cities of the tour or subtour that `start` is in.
fn walk_along(neighbours: &[[u32; 2]], start: u32) -> impl Iterator<Item = u32> {
    let (mut before, mut city) = (neighbours[start as usize][0], start);
    let mut done = false;
    std::iter::from_fn(move || {
        if done {
            return None;
        }
        let here = city;
        let [a, b] = neighbours[here as usize];
        (before, city) = (here, if a == before { b } else { a });
        done = city == start;
        Some(here)
    })
}

/// Takes edges out of a tour and puts others in, as far as the neighbours of each city go.
fn rewire(neighbours: &mut [[u32; 2]], removed: &[Edge], added: &[Edge]) {
    for &[a, b] in removed {
        replace(neighbours, a, b, NONE);
        replace(neighbours, b, a, NONE);
    }
    for &[a, b] in added {
        replace(neighbours, a, NONE, b);
        replace(neighbours, b, NONE, a);
    }
}

/// Puts `new` in the place of `old`, which has to be there.
fn replace(pairs: &mut [[u32; 2]], city: u32, old: u32, new: u32) {
    let pair = &mut pairs[city as usize];
    let place = usize::from(pair[0] != old);
    debug_assert_eq!(pair[place], old);
    pair[place] = new;
}
