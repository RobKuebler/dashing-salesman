//! Ticket 11: one EAX run on several threads. The threads share all tours, and each has its own memory for making tours
//! and children.
//!
//! Different from the library, where every child replaces its parent at once: here all pairs of a generation see the
//! tours and the edge counts from its start, and the children take their places at its end. So the result does not
//! depend on the number of threads, unless the time runs out.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

use super::*;

/// How to spread a run.
#[derive(Clone, Copy)]
pub(crate) struct Plan {
    pub(crate) threads: usize,
    /// Time on the clock that is planned per tour and city. The library plans 50 microseconds, on one thread.
    pub(crate) time_per_tour: Duration,
}

/// The library's `combine_tours` on several threads. Also returns the number of generations.
pub(crate) fn combine_tours_spread<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    plan: Plan,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<(Vec<usize>, u64), Error> {
    let Limit::Time { began, budget } = watch.limit else {
        panic!("needs a time budget");
    };
    let mut best = Member::new(costs, first);
    let mut generations = 0;
    while !watch.time_is_up_now()? {
        let left = budget.saturating_sub(watch.elapsed);
        let half = Limit::Time {
            began,
            budget: watch.elapsed + left / 2,
        };
        let count = planned_tours(left, costs.cities(), plan.time_per_tour);
        let members = first_tours(
            costs,
            candidates,
            best,
            count,
            plan.threads,
            half,
            watch.stop,
            random,
        )?;
        // measure.py keeps these lines. Only for the first population, because small instances have very many.
        let log = |what: &str| {
            if generations == 0 {
                eprintln!(
                    "eax {what} pop={} planned={count} at={:.2}",
                    members.len(),
                    watch.now().as_secs_f64()
                );
            }
        };
        log("start");
        let mut population = Spread::new(costs, candidates, members, plan.threads);
        let singles = population.evolve(Stage::SingleLoops, usize::MAX, watch, random)?;
        if generations == 0 {
            eprintln!(
                "eax switch generation={singles} at={:.2}",
                watch.now().as_secs_f64()
            );
        }
        generations += singles + population.evolve(Stage::Blocks, usize::MAX, watch, random)?;
        best = cheapest(population.members);
    }
    Ok((best.order(), generations as u64))
}

fn cheapest(members: Vec<Member>) -> Member {
    let best = members.into_iter().min_by(|a, b| a.cost.total_cmp(&b.cost));
    best.expect("there is at least the first tour")
}

/// How many tours there should be if this much time is left.
pub(crate) fn planned_tours(left: Duration, cities: usize, time_per_tour: Duration) -> usize {
    let count = left.div_duration_f64(time_per_tour.saturating_mul(cities as u32));
    (count as usize).clamp(FEWEST_TOURS, MOST_TOURS)
}

/// `first`, and tours that the local search makes from random orders, `count` in total if the limit allows it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn first_tours<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Member,
    count: usize,
    threads: usize,
    limit: Limit,
    stop: &AtomicBool,
    random: &mut Random,
) -> Result<Vec<Member>, Error> {
    let seed = random.next();
    let made = share_out(&mut vec![(); threads], count - 1, |_, number| {
        let watch = &mut Watch::new(limit, stop);
        let mut order: Vec<_> = (0..costs.cities()).collect();
        Random(seed.wrapping_add(number as u64)).shuffle(&mut order);
        let (search, _) = Search::improved(costs, candidates, order, watch)?;
        // A tour that is not finished in time is dropped.
        Ok((!watch.time_is_up_now()?).then(|| Member::new(costs, search.order())))
    })?;
    Ok(std::iter::once(first)
        .chain(made.into_iter().map(|(_, member)| member))
        .collect())
}

/// Gives the jobs from 0 to `jobs` to the workers, one thread each, always the next one to whoever is free. A worker
/// that gets `None` stops. Returns the results in the order of the jobs, with their numbers.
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
    let done: Result<Vec<_>, Error> = thread::scope(|scope| {
        let threads: Vec<_> = (workers.iter_mut())
            .map(|worker| scope.spawn(move || run(worker)))
            .collect();
        threads
            .into_iter()
            .map(|thread| thread.join().expect("no worker panics"))
            .collect()
    });
    let mut done: Vec<_> = done?.into_iter().flatten().collect();
    done.sort_unstable_by_key(|&(job, _)| job);
    Ok(done)
}

/// The library's `Population` on several threads.
pub(crate) struct Spread<'a, C> {
    pub(crate) members: Vec<Member>,
    counts: EdgeCounts,
    /// One per thread.
    crossovers: Vec<Crossover<'a, C>>,
}

impl<'a, C: Costs> Spread<'a, C> {
    pub(crate) fn new(
        costs: &'a C,
        candidates: &'a Candidates,
        members: Vec<Member>,
        threads: usize,
    ) -> Self {
        Self {
            counts: EdgeCounts::new(&members),
            crossovers: (0..threads)
                .map(|_| Crossover::new(costs, candidates, members[0].cost))
                .collect(),
            members,
        }
    }

    /// As in the library, but ends after `most` generations at the latest, and returns how many there were.
    pub(crate) fn evolve(
        &mut self,
        stage: Stage,
        most: usize,
        watch: &Watch,
        random: &mut Random,
    ) -> Result<usize, Error> {
        let (mut best, mut last_gain) = (f64::INFINITY, 0);
        for generation in 0..most {
            if generation - last_gain > PATIENCE.max(generation / 10)
                || !self.next_generation(stage, watch, random)?
            {
                return Ok(generation);
            }
            let cost = self
                .members
                .iter()
                .map(|member| member.cost)
                .fold(f64::INFINITY, f64::min);
            if cost < best - self.crossovers[0].tolerance {
                (best, last_gain) = (cost, generation);
            }
        }
        Ok(most)
    }

    /// Combines every tour with a random other one. Returns `false` if there is nothing left to combine, or no time.
    fn next_generation(
        &mut self,
        stage: Stage,
        watch: &Watch,
        random: &mut Random,
    ) -> Result<bool, Error> {
        random.shuffle(&mut self.members);
        let seed = random.next();
        let (members, counts) = (&self.members, &self.counts);
        let pairs = share_out(&mut self.crossovers, members.len(), |crossover, i| {
            let watch = &mut Watch::new(watch.limit, watch.stop);
            if watch.time_is_up_now()? {
                return Ok(None);
            }
            let random = &mut Random(seed.wrapping_add(i as u64));
            let parents = [&members[i], &members[(i + 1) % members.len()]];
            let loops = crossover.loops(parents, random);
            let child = (crossover
                .children(parents, &loops, stage, watch, random)?
                .into_iter())
            .map(|child| (counts.value(&child), child))
            .max_by(|a, b| a.0.total_cmp(&b.0));
            let born = child.map(|(_, child)| (crossover.born(parents[0], &child), child));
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

/// The library's EAX and ours for the same number of generations, from the same tours. Returns the cost of the best
/// tour and the mean of all, for both after each stage: `[library, ours]`.
pub(crate) fn compare<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    tours: usize,
    generations: usize,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<[[(f64, f64); 2]; 2], Error> {
    let first = Member::new(costs, first);
    let ours = first_tours(
        costs,
        candidates,
        first,
        tours,
        threads,
        watch.limit,
        watch.stop,
        random,
    )?;
    let mut library: Vec<_> = ours
        .iter()
        .map(|member| Member::new(costs, member.order()))
        .collect();
    let summary = |members: &[Member]| {
        let costs = || members.iter().map(|member| member.cost);
        (
            costs().fold(f64::INFINITY, f64::min),
            costs().sum::<f64>() / members.len() as f64,
        )
    };
    let mut spread = Spread::new(costs, candidates, ours, threads);
    let mut results = [[(0.0, 0.0); 2]; 2];
    for (number, stage) in [Stage::SingleLoops, Stage::Blocks].into_iter().enumerate() {
        let mut population = Population::new(costs, candidates, &mut library);
        for _ in 0..generations {
            population.next_generation(stage, watch, random)?;
            spread.next_generation(stage, watch, random)?;
        }
        results[0][number] = summary(&library);
        results[1][number] = summary(&spread.members);
    }
    Ok(results)
}
