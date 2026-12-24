//! The search behind the heuristic solve. It improves a tour until no small move helps, then
//! changes it at random places, repairs it, and keeps or undoes the result, until the time is up.

use std::collections::VecDeque;
use std::time::Duration;

use crate::candidates::Candidates;
use crate::city_prices::city_prices;
use crate::costs::{Costs, Priced};
use crate::error::Error;
use crate::greedy_edge_matching::{greedy_edge_matching, greedy_edge_matching_after};
use crate::instance::EndpointMode;
use crate::random::Random;
use crate::tour::{Exchange, MAX_EDGES, Tour};
use crate::watch::{Limit, Watch};

/// How many candidates a move tries for its first, second and third new edge.
const BREADTH: [usize; MAX_EDGES - 1] = [8, 8, 3];

/// How many steps from candidate to candidate lie between the places that a kick changes.
const WALK_STEPS: usize = 10;
/// Half of the kicks begin at the worst placed of this many random cities.
const CITIES_TO_COMPARE: usize = 8;
/// A kick cuts the tour into four stretches and visits them in the order 1, 4, 3, 2 without
/// reversing any (a double bridge). This is the end that each end gets joined to.
const DOUBLE_BRIDGE: [u8; 8] = [5, 4, 7, 6, 1, 0, 3, 2];

/// The temperature the kicks start with, in mean edges.
const MATRIX_TEMPERATURE: f64 = 0.3;
/// The same for coordinates, for each millisecond of time budget per city.
const TEMPERATURE_PER_MILLISECOND: f64 = 0.1;
/// Stands in for the clock if the number of kicks is fixed.
const KICKS_PER_MILLISECOND: f64 = 20.0;

/// Finds a very good round trip for a symmetric instance.
pub(crate) fn find_tour<C: Costs>(
    costs: &C,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let start = greedy_edge_matching(costs, EndpointMode::RoundTrip, watch.stop)?;
    // Up to 3 cities, all tours cost the same.
    if costs.cities() <= 3 {
        return Ok(start);
    }
    let Some(xy) = costs.coordinates() else {
        return match Candidates::new(costs, watch)? {
            Some(candidates) => improve_tour(costs, &candidates, start, watch, seed),
            None => Ok(start),
        };
    };
    let Some((prices, closest)) = city_prices(costs, xy, watch)? else {
        return Ok(start);
    };
    let priced = &Priced::new(costs, prices);
    let closest = move |city| closest.of(city).collect();
    let Some(candidates) = Candidates::starting_with(priced, closest, watch)? else {
        return Ok(start);
    };
    // Prices make a much better start than distances alone. The first one was only for the case that
    // the time runs out.
    let edges = &candidates.edges();
    let start = greedy_edge_matching_after(costs, EndpointMode::RoundTrip, edges, watch.stop)?;
    improve_tour(priced, &candidates, start, watch, seed)
}

fn improve_tour<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    start: Vec<usize>,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let mut search = Search::new(costs, candidates, start);
    search.run(watch, &mut Random(seed))?;
    Ok(search.tour().map(|city| city as usize).collect())
}

pub(crate) struct Search<'a, C> {
    costs: &'a C,
    candidates: &'a Candidates,
    tour: Tour,
    /// The cities where a move may help, because something changed there. Each at most once.
    queue: VecDeque<u32>,
    queued: Vec<bool>,
    /// The edges that the move being tried takes out, in the order it does so.
    removed: [Removed; MAX_EDGES],
    /// What the tour cost at the last [`keep`](Self::keep), without prices and apart from rounding
    /// errors.
    cost: f64,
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
    /// Starts from the order `start` of at least 4 cities.
    pub(crate) fn new(costs: &'a C, candidates: &'a Candidates, start: Vec<usize>) -> Self {
        let cities = start.len();
        let tour = Tour::new(start.into_iter().map(|city| city as u32).collect());
        let cost = |&city: &u32| {
            // The changes are the same with and without prices, so the total stays without them.
            costs.cost_without_prices(city as usize, tour.next(city) as usize)
        };
        let mut search = Self {
            costs,
            candidates,
            queue: tour.order().iter().copied().collect(),
            queued: vec![true; cities],
            cost: tour.order().iter().map(cost).sum(),
            tour,
            removed: Default::default(),
            change: 0.0,
            tolerance: 0.0,
        };
        search.keep();
        search
    }

    /// What an edge of the tour cost on average at the last [`keep`](Self::keep), without prices.
    pub(crate) fn mean_edge(&self) -> f64 {
        self.cost / self.queued.len() as f64
    }

    pub(crate) fn tour(&self) -> impl Iterator<Item = u32> {
        self.tour.order().iter().copied()
    }

    /// What the tour costs more than at the last [`keep`](Self::keep).
    #[cfg(test)]
    pub(crate) fn change(&self) -> f64 {
        self.change
    }

    fn run(&mut self, watch: &mut Watch, random: &mut Random) -> Result<(), Error> {
        self.improve_all(watch, true)?;
        let began = watch.elapsed;
        let start = self.start_temperature(watch.limit);
        for kicks in 0.. {
            watch.time_is_up()?;
            let temperature = start * watch.share_left(began, kicks);
            if temperature <= 0.0 {
                break;
            }
            self.kick(random);
            self.improve_all(watch, false)?;
            // Worse tours are accepted too, less and less often.
            let limit = temperature * self.mean_edge();
            if self.change <= 0.0 || random.unit() < (-self.change / limit).exp() {
                self.keep();
            } else {
                self.undo();
            }
        }
        Ok(())
    }

    fn start_temperature(&self, limit: Limit) -> f64 {
        if self.costs.coordinates().is_none() {
            return MATRIX_TEMPERATURE;
        }
        let milliseconds = match limit {
            Limit::Time { budget, .. } => budget.div_duration_f64(Duration::from_millis(1)),
            Limit::Kicks(kicks) => kicks as f64 / KICKS_PER_MILLISECOND,
        };
        let per_city = milliseconds / self.queued.len() as f64;
        (TEMPERATURE_PER_MILLISECOND * per_city).clamp(0.1, 1.0)
    }

    /// Makes all moves since the last call final.
    pub(crate) fn keep(&mut self) {
        self.tour.keep();
        self.cost = (self.cost + self.change).max(0.0);
        self.change = 0.0;
        // This follows the tour because the starting tour may use missing connections at a huge
        // cost. Measured by those, no later gain would count.
        self.tolerance = (1e-7 * self.mean_edge()).max(1e-12 * self.costs.largest());
    }

    /// Takes back all moves since the last [`keep`](Self::keep).
    pub(crate) fn undo(&mut self) {
        while self.tour.undo() {}
        self.change = 0.0;
    }

    /// The local search: improves the tour until no city is left in the queue or the time is up.
    ///
    /// With `keep`, all moves are final at once. The first local search needs that, because
    /// remembering its many moves would take a lot of memory.
    pub(crate) fn improve_all(&mut self, watch: &mut Watch, keep: bool) -> Result<(), Error> {
        while !watch.time_is_up()? {
            let Some(city) = self.next_in_queue() else {
                break;
            };
            while self.improve(city) {}
            if keep {
                self.keep();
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
            self.extend(1, self.cost(edge.near, edge.far))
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
        for &(cost, to) in candidates.of(from).iter().take(BREADTH[count - 1]) {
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
                if self.removed[..count].iter().any(taken) {
                    continue;
                }
                self.removed[count] = edge;
                let gain = gain + self.cost(edge.near, edge.far);
                // If the move is back at its first city, no edge can close it.
                if edge.far != first && gain - self.cost(edge.far, first) > self.tolerance {
                    let exchange = self.exchange(count + 1);
                    if exchange.makes_one_tour() {
                        self.apply(&exchange);
                        return true;
                    }
                }
                if count + 1 < MAX_EDGES && self.extend(count + 1, gain) {
                    return true;
                }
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

    fn apply(&mut self, exchange: &Exchange) {
        let ends = self.tour.ends(exchange);
        for (end, &other) in exchange.joined().iter().enumerate() {
            // Every edge has two ends, but counts once.
            if end % 2 == 0 {
                self.change -= self.cost(ends[end], ends[end + 1]);
            }
            if end < usize::from(other) {
                self.change += self.cost(ends[end], ends[usize::from(other)]);
            }
            let city = ends[end];
            if !self.queued[city as usize] {
                self.queued[city as usize] = true;
                self.queue.push_back(city);
            }
        }
        self.tour.apply(exchange);
    }

    /// Changes the tour around a random place, whether that helps or not.
    pub(crate) fn kick(&mut self, random: &mut Random) {
        let first = self.place_to_kick(random);
        let mut positions = [self.tour.position(first); 4];
        for i in 1..positions.len() {
            let mut city = first;
            let mut steps = 0;
            // Every city has at least 3 candidates, so the walk always gets to a new place.
            while steps < WALK_STEPS || positions[..i].contains(&self.tour.position(city)) {
                let candidates = self.candidates.of(city);
                city = candidates[random.below(candidates.len())].1;
                steps += 1;
            }
            positions[i] = self.tour.position(city);
        }
        positions.sort_unstable();
        self.apply(&Exchange::new(&positions, &DOUBLE_BRIDGE));
    }

    fn place_to_kick(&self, random: &mut Random) -> u32 {
        let cities = self.queued.len();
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

    /// How much more it costs to go from `city` to the next one than to its cheapest candidate.
    fn detour(&self, city: u32) -> f64 {
        self.cost(city, self.tour.next(city)) - self.candidates.of(city)[0].0
    }

    #[inline]
    fn cost(&self, from: u32, to: u32) -> f64 {
        self.costs.cost(from as usize, to as usize)
    }
}
