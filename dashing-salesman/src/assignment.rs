//! The assignment problem: every city gets one city to go on to, each city is the next one of exactly
//! one other, and all of that costs as little as possible. A tour is such an assignment too, but an
//! assignment may also consist of several circles. So no tour is cheaper.

use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::AtomicBool;

use crate::cheapest_arcs::CheapestArcs;
use crate::costs::Rows;
use crate::error::{Error, check_stop};
use crate::rows::for_rows;
use crate::watch::{Limit, Watch};

/// How many of the cheapest arcs out of and into each city there are to begin with.
const OUT_OF_EACH: usize = 10;
const INTO_EACH: usize = 5;
/// How many arcs a city gets at a time when some are missing.
const MORE_ARCS: usize = 12;
/// Row reduction can take very long when the prices only fall in tiny steps. After this many steps
/// per city, the searches do the rest.
const STEPS_PER_CITY: usize = 50;
/// Stands in where a city has no partner yet.
const NONE: u32 = u32::MAX;

/// A cheapest assignment, and prices that prove it.
///
/// If all costs are whole numbers and none of the sums reaches 2^50, everything here is exact.
/// Otherwise `next` is only the best one apart from rounding errors, and `cost` and `prices` are
/// rounded. [`bound`](Self::bound) allows for that.
pub(crate) struct Assignment {
    /// Which city to go on to from each one.
    pub(crate) next: Vec<u32>,
    pub(crate) cost: f64,
    /// First a price for leaving each city, then one for entering each. With them, no arc costs less
    /// than 0, and those of the assignment cost exactly 0. The first is only true up to one rounding
    /// per arc.
    pub(crate) prices: Vec<f64>,
}

impl Assignment {
    /// What the prices prove: no tour and no other assignment costs less than this. `whole` says
    /// whether all costs are whole numbers.
    ///
    /// Each price is used once by every tour, and what is left of its arcs is not below 0. So it costs
    /// at least as much as all prices are below 0 together. That holds for any prices for entering, as
    /// long as those for leaving are calculated from them, however the solver got there.
    ///
    /// With whole numbers below 2^53, no step rounds. Otherwise, `eps` being 2^-52:
    ///
    /// 1. Each price for leaving is one rounded difference, off by at most `eps` / 2 of itself.
    /// 2. Adding up 2 * `cities` prices is off by at most `cities` * `eps` * the sum of their sizes.
    /// 3. What other methods report as the cost of a tour is a sum too, and can be `cities` * `eps` / 2
    ///    times that cost too low.
    ///
    /// The margin is 4 * (`cities` + 1) * `eps` * the sum of the sizes. That is more than all three for
    /// tours that cost at most twice this sum. Dearer ones are far above the bound anyway, because it
    /// cannot be above the sum.
    pub(crate) fn bound(&self, whole: bool) -> f64 {
        let value = -self.prices.iter().sum::<f64>();
        let size = self.prices.iter().map(|price| price.abs()).sum::<f64>();
        let bound = if whole && size < 1.0 / f64::EPSILON {
            value
        } else {
            let margin = 4.0 * (self.next.len() + 1) as f64 * f64::EPSILON * size;
            let bound = value - margin;
            if whole { bound.ceil() } else { bound }
        };
        debug_assert!(
            bound <= self.cost || bound.is_nan(),
            "{bound} > {}",
            self.cost
        );
        // Also if the largest possible costs have led to infinite numbers.
        if bound > 0.0 { bound } else { 0.0 }
    }
}

/// Solves the assignment problem for at least 2 cities.
///
/// It only looks at a few arcs per city, and adds more until no other arc would help.
pub(crate) fn assignment<C: Rows>(
    costs: &C,
    threads: usize,
    stop: &AtomicBool,
) -> Result<Assignment, Error> {
    let entering = costs.cheapest_into(None, threads, stop)?;
    let lowered: Vec<_> = entering.iter().map(|price| -price).collect();
    let none = vec![0.0; costs.cities()];
    let cheapest = CheapestArcs::new(costs, &none, &lowered, OUT_OF_EACH, threads, stop)?;
    let watch = Watch::new(Limit::Kicks(0), stop);
    let assignment = assignment_from(costs, &cheapest, entering, threads, watch)?;
    Ok(assignment.expect("there is no time budget"))
}

/// The same for someone who already knows cheap arcs, and what entering each city may cost. Any arcs and prices
/// lead to a cheapest assignment, but good ones much faster.
///
/// Returns `None` if the time is up first. The prices until then would be much worse as a start for everything else.
pub(crate) fn assignment_from<C: Rows>(
    costs: &C,
    cheapest: &CheapestArcs,
    entering: Vec<f64>,
    threads: usize,
    watch: Watch,
) -> Result<Option<Assignment>, Error> {
    let mut solver = Solver::new(costs, cheapest, entering, threads, watch)?;
    loop {
        solver.take_free_arcs();
        solver.reduce_rows()?;
        solver.search_for_the_rest()?;
        if solver.watch.time_is_up_now()? {
            return Ok(None);
        }
        if !solver.add_missing_arcs()? {
            return Ok(Some(solver.finished()));
        }
    }
}

/// Here, a price for entering is what an arc may cost because of the city it leads to, and one for
/// leaving what it may cost because of the city it comes from. In the result, both change their sign.
struct Solver<'a, C> {
    costs: &'a C,
    threads: usize,
    watch: Watch<'a>,
    /// Some arcs out of each city, as cost and city. They always contain a full assignment. Otherwise
    /// the prices could rise without end.
    arcs: Vec<Vec<(f64, u32)>>,
    leaving: Vec<f64>,
    entering: Vec<f64>,
    next: Vec<u32>,
    previous: Vec<u32>,
}

impl<'a, C: Rows> Solver<'a, C> {
    fn new(
        costs: &'a C,
        cheapest: &CheapestArcs,
        entering: Vec<f64>,
        threads: usize,
        watch: Watch<'a>,
    ) -> Result<Self, Error> {
        let cities = costs.cities();
        let mut arcs = cheapest.out_of.clone();
        for (to, into) in cheapest.into.iter().enumerate() {
            for &(priced, from) in into.iter().take(INTO_EACH) {
                arcs[from as usize].push((priced, to as u32));
            }
        }
        for (from, arcs) in arcs.iter_mut().enumerate() {
            arcs.sort_unstable_by_key(|&(_, to)| to);
            arcs.dedup_by_key(|&mut (_, to)| to);
            for (cost, to) in arcs {
                *cost = costs.cost(from, *to as usize);
            }
        }
        let mut solver = Self {
            costs,
            threads,
            watch,
            arcs,
            leaving: vec![0.0; cities],
            entering,
            next: vec![NONE; cities],
            previous: vec![NONE; cities],
        };
        solver.add_full_assignment()?;
        for from in 0..cities {
            solver.leaving[from] = solver.cheapest_listed(from);
        }
        Ok(solver)
    }

    fn cost(&self, from: usize, to: u32) -> f64 {
        self.costs.cost(from, to as usize)
    }

    /// The cheapest listed arc out of a city, without what the city it leads to accounts for.
    fn cheapest_listed(&self, from: usize) -> f64 {
        let arcs = self.arcs[from].iter();
        arcs.map(|&(cost, to)| cost - self.entering[to as usize])
            .fold(f64::INFINITY, f64::min)
    }

    /// Makes sure that the listed arcs contain a full assignment: each city takes the cheapest free
    /// one, and if there is none among its arcs, it gets another arc.
    fn add_full_assignment(&mut self) -> Result<(), Error> {
        let cities = self.costs.cities();
        let (mut next, mut taken) = (vec![NONE; cities], vec![false; cities]);
        for (from, next) in next.iter_mut().enumerate() {
            let free = self.arcs[from].iter().filter(|arc| !taken[arc.1 as usize]);
            let left = |&(cost, to): &(f64, u32)| cost - self.entering[to as usize];
            if let Some(&(_, to)) = free.min_by(|a, b| left(a).total_cmp(&left(b))) {
                *next = to;
                taken[to as usize] = true;
            }
        }
        let mut free: Vec<_> = (0..cities as u32)
            .filter(|&to| !taken[to as usize])
            .collect();
        for from in 0..cities {
            if next[from] != NONE {
                continue;
            }
            check_stop(self.watch.stop)?;
            let left = |to: u32| self.cost(from, to) - self.entering[to as usize];
            let others = (0..free.len()).filter(|&place| free[place] as usize != from);
            let best = others.min_by(|&a, &b| left(free[a]).total_cmp(&left(free[b])));
            let to = match best {
                Some(place) => free.swap_remove(place),
                None => {
                    // Only the city itself is left, so it trades with another one.
                    let other = (0..cities).find(|&other| next[other] != NONE);
                    let other = other.expect("all other cities have a next one");
                    let cost = self.cost(other, from as u32);
                    self.arcs[other].push((cost, from as u32));
                    std::mem::replace(&mut next[other], from as u32)
                }
            };
            next[from] = to;
            let cost = self.cost(from, to);
            self.arcs[from].push((cost, to));
        }
        Ok(())
    }

    fn join(&mut self, from: usize, to: u32) {
        self.next[from] = to;
        self.previous[to as usize] = from as u32;
    }

    /// Takes arcs that cost no more than the prices allow and lead to a city without a partner.
    fn take_free_arcs(&mut self) {
        for from in 0..self.next.len() {
            if self.next[from] != NONE {
                continue;
            }
            let found = self.arcs[from].iter().find(|&&(cost, to)| {
                self.previous[to as usize] == NONE
                    && cost - self.entering[to as usize] <= self.leaving[from]
            });
            if let Some(&(_, to)) = found {
                self.join(from, to);
            }
        }
    }

    /// The row reduction of Jonker and Volgenant. A city without a partner takes its cheapest one, and
    /// lowers the price for entering that one until the second cheapest is as good. If another city
    /// loses its partner that way, it is next. Much faster than a search for each city.
    fn reduce_rows(&mut self) -> Result<(), Error> {
        let mut steps_left = STEPS_PER_CITY * self.next.len();
        for _ in 0..2 {
            for first in 0..self.next.len() {
                if self.next[first] != NONE {
                    continue;
                }
                if self.watch.time_is_up()? {
                    return Ok(());
                }
                let mut from = first;
                // Two cities that take the same partner from each other can go on for long.
                while steps_left > 0 {
                    steps_left -= 1;
                    let mut cheapest = [(f64::INFINITY, NONE); 2];
                    for &(cost, to) in &self.arcs[from] {
                        let left = cost - self.entering[to as usize];
                        if left < cheapest[0].0 {
                            cheapest = [(left, to), cheapest[0]];
                        } else if left < cheapest[1].0 {
                            cheapest[1] = (left, to);
                        }
                    }
                    let [(lowest, mut to), (second, other)] = cheapest;
                    if other == NONE {
                        break;
                    }
                    self.leaving[from] = second;
                    let lowered = second > lowest;
                    if lowered {
                        self.entering[to as usize] -= second - lowest;
                    } else if self.previous[to as usize] != NONE {
                        to = other;
                    }
                    let loser = self.previous[to as usize];
                    self.join(from, to);
                    if loser == NONE {
                        break;
                    }
                    self.next[loser as usize] = NONE;
                    if !lowered {
                        break;
                    }
                    from = loser as usize;
                }
            }
        }
        Ok(())
    }

    /// Finds a partner for every city that still has none: along the cheapest way of arcs on which
    /// others hand on their partners, up to a city that is still free (Dijkstra's method).
    fn search_for_the_rest(&mut self) -> Result<(), Error> {
        let cities = self.next.len();
        let (mut dearer, mut came_from) = (vec![f64::INFINITY; cities], vec![NONE; cities]);
        let mut done = vec![false; cities];
        for first in 0..cities {
            if self.next[first] != NONE {
                continue;
            }
            let (mut from, mut so_far) = (first, 0.0);
            let (mut seen, mut waiting) = (Vec::new(), BinaryHeap::new());
            let last = loop {
                if self.watch.time_is_up()? {
                    return Ok(());
                }
                for &(cost, to) in &self.arcs[from] {
                    let left = cost - self.leaving[from] - self.entering[to as usize];
                    // Rounding may leave a bit less than 0.
                    let total = so_far + left.max(0.0);
                    let best = &mut dearer[to as usize];
                    if total < *best {
                        if best.is_infinite() {
                            seen.push(to);
                        }
                        *best = total;
                        came_from[to as usize] = from as u32;
                        // From 0 on, the bits of numbers are in the same order as the numbers.
                        waiting.push(Reverse((total.to_bits(), to)));
                    }
                }
                let to = loop {
                    let Reverse((_, to)) = waiting.pop().expect("a full assignment exists");
                    if !std::mem::replace(&mut done[to as usize], true) {
                        break to;
                    }
                };
                if self.previous[to as usize] == NONE {
                    break to;
                }
                from = self.previous[to as usize] as usize;
                so_far = dearer[to as usize];
            };
            let total = dearer[last as usize];
            self.leaving[first] += total;
            for &to in &seen {
                let place = to as usize;
                if done[place] && to != last {
                    self.entering[place] -= total - dearer[place];
                    self.leaving[self.previous[place] as usize] += total - dearer[place];
                }
                dearer[place] = f64::INFINITY;
                done[place] = false;
            }
            let mut to = last;
            loop {
                let from = came_from[to as usize] as usize;
                let before = self.next[from];
                self.join(from, to);
                if from == first {
                    break;
                }
                to = before;
            }
        }
        Ok(())
    }

    /// Looks at all arcs, and lists the cheapest ones that cost less than the prices allow. Their
    /// cities then need a new partner. Returns whether there were any.
    fn add_missing_arcs(&mut self) -> Result<bool, Error> {
        let cities = self.next.len();
        let (found, _) = for_rows(
            cities,
            self.threads,
            self.watch.stop,
            Vec::new(),
            |space, rows| {
                rows.map(|from| self.missing_arcs(from, space))
                    .collect::<Vec<_>>()
            },
        )?;
        let mut added = false;
        for (from, (lowest, missing)) in found.into_iter().flatten().enumerate() {
            // So no arc is below its prices in the end, not even through rounding.
            self.leaving[from] = lowest;
            if missing.is_empty() {
                continue;
            }
            self.arcs[from].extend(missing);
            self.previous[self.next[from] as usize] = NONE;
            self.next[from] = NONE;
            added = true;
        }
        Ok(added)
    }

    /// The lowest cost out of a city with the prices for entering, and the cheapest arcs that are missing in the
    /// list.
    fn missing_arcs(&self, from: usize, space: &mut Vec<f64>) -> (f64, Vec<(f64, u32)>) {
        let listed = self.cheapest_listed(from);
        let row = self.costs.row(from, space);
        let left = |to: usize| row[to] - self.entering[to];
        let lowest = (0..from).map(left).fold(f64::INFINITY, f64::min);
        let lowest = (from + 1..row.len()).map(left).fold(lowest, f64::min);
        if lowest >= listed {
            return (lowest, Vec::new());
        }
        // Differences as small as rounding errors are not worth another round. For whole numbers
        // up to 2^50, that is less than 1.
        let mut missing: Vec<_> = (0..row.len())
            .filter(|&to| {
                let size = row[to] + self.entering[to].abs() + listed.abs();
                to != from && left(to) < listed - 4.0 * f64::EPSILON * size
            })
            .map(|to| (left(to), to as u32))
            .collect();
        missing.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        missing.truncate(MORE_ARCS);
        let arcs = missing.into_iter().map(|(_, to)| (row[to as usize], to));
        (lowest, arcs.collect())
    }

    fn finished(self) -> Assignment {
        let next = self.next.iter().enumerate();
        Assignment {
            cost: next.map(|(from, &to)| self.cost(from, to)).sum(),
            prices: self
                .leaving
                .iter()
                .chain(&self.entering)
                .map(|price| -price)
                .collect(),
            next: self.next,
        }
    }
}
