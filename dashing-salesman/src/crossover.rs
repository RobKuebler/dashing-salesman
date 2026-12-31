//! Combines many different tours into better ones (edge assembly
//! crossover, EAX, after Nagata and Kobayashi).
//!
//! Two tours of the same cities differ in some edges. Those split into loops that take turns between an
//! edge of the first and an edge of the second tour (AB-cycles in the papers). Exchanging the edges of one
//! loop keeps two edges at every city, but may leave several subtours, which are then merged. So a child
//! has nearly only edges that one of its parents has, and those are mostly good ones.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::iter;
use std::panic::resume_unwind;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::Duration;

use crate::candidates::Candidates;
use crate::costs::Costs;
use crate::error::Error;
use crate::random::Random;
use crate::tour::Tour;
use crate::watch::{Limit, Watch};

/// The share of the time after the first tour in which the others may begin. With half of it, too little was left
/// to combine 10,000 cities, and with a quarter, there were too few tours at 0.05 ms per city (ticket 17).
const TIME_FOR_TOURS: f64 = 1.0 / 3.0;
/// With more tours, those that are made last would hardly add anything new.
const MOST_TOURS: usize = 300;
/// All tours together visit at most this many cities, so that they and their children fit into half a gigabyte.
const MOST_CITIES: usize = 30_000_000;

/// [Taking over all loops at once](Population::take_over) ends once a generation gains less than this share of
/// what the first one did. With half, the tours were not better (ticket 17).
const LEAST_GAIN: f64 = 0.25;
/// [`cross`] ends after this many tries in a row without a better tour. Loops are random, so the second one can still
/// find something.
const TRIES_TO_CROSS: usize = 2;

/// How many children a pair of tours gets. The best one replaces its first parent.
const CHILDREN: usize = 30;
/// A stage ends after this many generations in a row without a better tour, or after a tenth of its
/// generations if that is more.
const PATIENCE: usize = 50;

/// The search for a good [block](Stage::Blocks) ends after this many steps in a row without a better one.
const STEPS: usize = 20;
/// For how many steps at most a loop stays as it is after a change.
const LONGEST_REST: usize = 10;

/// Stands for no city and no end.
const NONE: u32 = u32::MAX;

/// The cities at its ends.
type Edge = [u32; 2];

/// Combines the tour `first` with as many different ones as there is time for, until they are all alike or the
/// time is up. `new_tour` makes them, and probably takes at least as long as `first` took. Returns the best one, which
/// is never worse than `first`.
///
/// If the costs are [skewed](Costs::SKEWED), only the mean of both directions counts. So stretches that two tours
/// visit in opposite directions are no difference between them, but `first` can be better after all.
///
/// With a fixed number of kicks there is no time to share, so there is nothing to combine.
pub(crate) fn combine_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    (first, took): (Vec<usize>, Duration),
    new_tour: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    if !C::SYMMETRIC {
        let halves = &Halves::new(costs);
        let candidates = &halves.candidates(candidates);
        let new_tour =
            |watch: &mut Watch, random: &mut Random| Ok(halves.split(&new_tour(watch, random)?));
        let first = (halves.split(&first), took);
        let best = combine(halves, candidates, first, new_tour, threads, watch, random)?;
        Ok(halves.join(&best))
    } else {
        combine(
            costs,
            candidates,
            (first, took),
            new_tour,
            threads,
            watch,
            random,
        )
    }
}

/// Crosses a few tours that began as the same one, and returns the result. It is never worse than the best of them.
///
/// They were changed in different places, so most of their loops have nothing to do with each other. Taking over
/// every loop that makes the best tour cheaper adds up what all of them gained.
pub(crate) fn cross_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    tours: Vec<Vec<usize>>,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    if !C::SYMMETRIC || C::SKEWED {
        let halves = &Halves::new(costs);
        let candidates = &halves.candidates(candidates);
        let tours = tours.iter().map(|tour| halves.split(tour)).collect();
        Ok(halves.join(&cross(halves, candidates, tours, watch, random)?))
    } else {
        cross(costs, candidates, tours, watch, random)
    }
}

fn combine<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    (first, took): (Vec<usize>, Duration),
    new_tour: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let first = (Member::new(costs, first), took);
    let mut members = different_tours(costs, first, new_tour, threads, watch, random)?;
    let mut population = Population::new(costs, candidates, &mut members, threads);
    population.take_over(watch, random)?;
    for stage in [Stage::SingleLoops, Stage::Blocks] {
        population.evolve(stage, watch, random)?;
    }
    let best = (members.into_iter()).min_by(|a, b| a.cost.total_cmp(&b.cost));
    Ok(best.expect("the first tour is there").order())
}

fn cross<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    tours: Vec<Vec<usize>>,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let mut tours: Vec<_> = (tours.into_iter())
        .map(|tour| Member::new(costs, tour))
        .collect();
    tours.sort_by(|a, b| b.cost.total_cmp(&a.cost));
    let mut best = tours.pop().expect("there is a tour to cross");
    let mut crossover = Crossover::new(costs, candidates, best.cost);
    // The edges can be split into loops in many ways, so another try may find more.
    let mut tries = 0;
    while tries < TRIES_TO_CROSS {
        tries += 1;
        for other in tours.iter().rev() {
            if watch.time_is_up_now()? {
                return Ok(best.order());
            }
            let before = best.cost;
            best = crossover.take_over_one_by_one(best, other, watch, random)?;
            if best.cost < before - crossover.tolerance {
                tries = 0;
            }
        }
    }
    Ok(best.order())
}

/// `first`, and all tours of `new_tour` that [begin early enough](TIME_FOR_TOURS). Only the end of the whole time
/// stops a tour that has begun, and then it is dropped.
pub(crate) fn different_tours<C: Costs>(
    costs: &C,
    (first, took): (Member, Duration),
    new_tour: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<Member>, Error> {
    watch.look()?;
    let mut members = vec![first];
    let Limit::Time { budget, .. } = watch.limit else {
        return Ok(members);
    };
    let left = budget.saturating_sub(watch.elapsed);
    let last_begin = watch.elapsed + left.mul_f64(TIME_FOR_TOURS);
    let (limit, stop, seed) = (watch.limit, watch.stop, random.next());
    let most = MOST_TOURS.min(MOST_CITIES / costs.cities());
    // Each thread remembers how long its last tour took, and does not begin one that would come too late.
    let mut workers = vec![took; threads];
    let made = share_out(&mut workers, most.saturating_sub(1), |last, number| {
        let watch = &mut Watch::new(limit, stop);
        watch.look()?;
        let began = watch.elapsed;
        if began >= last_begin || began + *last >= budget {
            return Ok(None);
        }
        let order = new_tour(watch, &mut Random(seed.wrapping_add(number as u64)))?;
        let in_time = !watch.time_is_up_now()?;
        *last = watch.elapsed - began;
        Ok(in_time.then(|| Member::new(costs, order)))
    })?;
    members.extend(made.into_iter().map(|(_, member)| member));
    Ok(members)
}

/// Gives the jobs from 0 to `jobs` to the workers, one thread each, always the next one to whoever is free.
/// The first worker runs on this thread, so there is always one, even if the system has no more threads.
/// A worker that gets `None` stops. Returns the results in the order of the jobs, with their numbers.
pub(crate) fn share_out<W: Send, T: Send>(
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
        let others = (threads.into_iter())
            .map(|thread| thread.join().unwrap_or_else(|panic| resume_unwind(panic)));
        iter::once(first).chain(others).collect()
    });
    let mut done: Vec<_> = done?.into_iter().flatten().collect();
    done.sort_unstable_by_key(|&(job, _)| job);
    Ok(done)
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

    fn copy(other: &Self) -> Self {
        Self {
            tour: Tour::new(other.tour.order().to_vec()),
            cost: other.cost,
        }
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
            crossovers: (0..threads)
                .map(|_| Crossover::new(costs, candidates, members[0].cost))
                .collect(),
            members,
        }
    }

    /// Lets every tour take over all loops of a random other one that make it cheaper, again and again. This is
    /// much faster than [`evolve`](Self::evolve), but the tours soon become alike.
    ///
    /// First each tour exchanges its loops all at once. When that slows down, it takes one after the other, which
    /// finds more.
    pub(crate) fn take_over(
        &mut self,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<(), Error> {
        let sum = |members: &[Member]| members.iter().map(|member| member.cost).sum::<f64>();
        let mut first_gain = None;
        let mut at_once = true;
        while !watch.time_is_up_now()? {
            random.shuffle(self.members);
            let before = sum(self.members);
            let (_, born) =
                self.for_each_pair(watch, random, |crossover, [a, b], watch, random| {
                    if at_once {
                        crossover.take_over_at_once(a, b, watch, random)
                    } else {
                        let first = Member::copy(a);
                        crossover
                            .take_over_one_by_one(first, b, watch, random)
                            .map(Some)
                    }
                })?;
            for (i, member) in born {
                self.members[i] = member;
            }
            let gain = before - sum(self.members);
            if at_once {
                at_once = gain > LEAST_GAIN * *first_gain.get_or_insert(gain);
            } else if gain <= self.crossovers[0].tolerance {
                break;
            }
        }
        Ok(())
    }

    /// Makes one generation after the other, until the tours no longer get better or are all the same, or
    /// the time is up.
    pub(crate) fn evolve(
        &mut self,
        stage: Stage,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<(), Error> {
        if watch.time_is_up_now()? {
            return Ok(());
        }
        let counts = &mut EdgeCounts::new(self.members);
        let (mut best, mut last_gain) = (f64::INFINITY, 0);
        for generation in 0.. {
            if generation - last_gain > PATIENCE.max(generation / 10)
                || !self.next_generation(stage, counts, watch, random)?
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

    /// Combines every tour with a random other one. Returns `false` if there is nothing left to combine, or
    /// no time.
    fn next_generation(
        &mut self,
        stage: Stage,
        counts: &mut EdgeCounts,
        watch: &Watch,
        random: &mut Random,
    ) -> Result<bool, Error> {
        random.shuffle(self.members);
        let seen = &*counts;
        let (in_time, pairs) =
            self.for_each_pair(watch, random, |crossover, parents, watch, random| {
                let loops = crossover.loops(parents, random);
                let child = crossover.best_child(parents, &loops, seen, stage, watch, random)?;
                let born = child.map(|child| (crossover.born(parents[0], &child), child));
                Ok(Some((!loops.is_empty(), born)))
            })?;
        let mut differ = false;
        for (i, (parents_differ, born)) in pairs {
            differ |= parents_differ;
            if let Some((member, child)) = born {
                counts.update(&child);
                self.members[i] = member;
            }
        }
        Ok(in_time && differ)
    }

    /// Runs `work` for every tour and the one after it, on all threads. All of them see the tours as they are
    /// now. Returns whether there was time for all pairs, and the results with the number of the first tour.
    fn for_each_pair<T: Send>(
        &mut self,
        watch: &Watch,
        random: &mut Random,
        work: impl Fn(
            &mut Crossover<'a, C>,
            [&Member; 2],
            &mut Watch,
            &mut Random,
        ) -> Result<Option<T>, Error>
        + Sync,
    ) -> Result<(bool, Vec<(usize, T)>), Error> {
        let (seed, members) = (random.next(), &*self.members);
        let (limit, stop) = (watch.limit, watch.stop);
        let done = share_out(&mut self.crossovers, members.len(), |crossover, i| {
            let watch = &mut Watch::new(limit, stop);
            if watch.time_is_up_now()? {
                return Ok(None);
            }
            let random = &mut Random(seed.wrapping_add(i as u64));
            let pair = [&members[i], &members[(i + 1) % members.len()]];
            Ok(Some(work(crossover, pair, watch, random)?))
        })?;
        let in_time = done.len() == members.len();
        let done = (done.into_iter()).filter_map(|(i, result)| Some((i, result?)));
        Ok((in_time, done.collect()))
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

    /// The first tour after exchanging all loops that gain something by themselves, if that makes it cheaper. The
    /// subtours they leave are only merged once, so this is fast.
    fn take_over_at_once(
        &mut self,
        first: &Member,
        second: &Member,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Option<Member>, Error> {
        let loops = self.loops([first, second], random);
        if watch.time_is_up_now()? {
            return Ok(None);
        }
        let gain = |found: &Loop| -> f64 {
            let gain = |i: usize| {
                let [a, b, c] = [i, i + 1, (i + 2) % found.len()].map(|i| found[i]);
                self.cost(a, b) - self.cost(b, c)
            };
            (0..found.len()).step_by(2).map(gain).sum()
        };
        let chosen: Vec<_> = (0..loops.len())
            .filter(|&number| gain(&loops[number]) > self.tolerance)
            .collect();
        if chosen.is_empty() {
            return Ok(None);
        }
        self.start_from(first);
        let child = self.child(first, &loops, &chosen);
        Ok(child.map(|child| self.born(first, &child)))
    }

    /// The first tour after taking over one loop after the other that makes it cheaper, merged subtours included.
    fn take_over_one_by_one(
        &mut self,
        mut first: Member,
        second: &Member,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Member, Error> {
        let loops = self.loops([&first, second], random);
        self.start_from(&first);
        for (number, found) in loops.iter().enumerate() {
            if watch.time_is_up_now()? {
                break;
            }
            // Merging the subtours of an earlier loop may have changed edges of this one.
            let next = found.iter().cycle().skip(1);
            let mut edges = found.iter().zip(next).enumerate();
            if !edges.all(|(i, (&a, &b))| first.has([a, b]) == (i % 2 == 0)) {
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
        // The subtour that each one was merged into, or itself.
        let mut merged_into: Vec<_> = (0..self.subtours.len()).collect();
        let sizes = self.subtours.iter().map(|subtour| subtour.cities);
        let mut queue: BinaryHeap<_> = sizes.zip(0..).map(Reverse).collect();
        let mut left = self.subtours.len();
        while left > 1 {
            let Reverse((size, smallest)) = queue.pop().expect("there are some");
            // Subtours that grew are in the queue again with their new size.
            if size != self.subtours[smallest].cities {
                continue;
            }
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
            let into = last_of(&merged_into, self.subtour_of(parent, c));
            merged_into[smallest] = into;
            self.subtours[into].cities += size;
            queue.push(Reverse((self.subtours[into].cities, into)));
            left -= 1;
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
                if last_of(merged_into, self.subtour_of(parent, c)) == subtour {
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

/// The subtour that `subtour` is part of by now. Small ones are merged into larger ones, so there are few steps.
fn last_of(merged_into: &[usize], mut subtour: usize) -> usize {
    while merged_into[subtour] != subtour {
        subtour = merged_into[subtour];
    }
    subtour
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
