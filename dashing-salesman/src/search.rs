//! The search behind the heuristic solve. It improves a tour until no small move helps, then
//! changes it at random places, repairs it, and keeps or undoes the result, until the time is up.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

use crate::candidates::Candidates;
use crate::city_prices::city_prices;
use crate::costs::{Costs, Priced};
use crate::crossover::{combine_tours, cross_tours, share_out};
use crate::error::Error;
use crate::greedy_edge_matching::greedy_edge_matching_after;
use crate::instance::EndpointMode;
use crate::long_edges::LongEdges;
use crate::path::with_round_trip;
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

/// The greedy tours to combine come from distances that are up to this share too long. With less, they would be too
/// much alike, and with more, too long.
const LARGEST_ERROR: f64 = 0.4;
/// How much of the time for kicks is left each time the threads put together what theirs gained. For the same number of
/// kicks, once and ten times were no better than three times (ticket 17). The third time comes a bit before the end,
/// because it needs time itself. Kicks use what is left of that.
const LEFT_WHEN_CROSSING: [f64; 4] = [2.0 / 3.0, 1.0 / 3.0, 0.01, 0.0];

/// Stands in for the clock if the number of kicks is fixed.
const KICKS_PER_MILLISECOND: f64 = 20.0;

/// Finds a very good tour or path for a symmetric instance. Paths need at least 6 cities,
/// because a kick would not find four places to cut in shorter ones.
///
/// The search itself is in [`full_search`].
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
    // A first tour over a whole matrix takes long, so with little time the candidates come first.
    let short = costs.coordinates().is_none()
        && costs.cities() > 3
        && watch.too_short_for_matrix(costs.cities());
    if short {
        if let Some(candidates) = Candidates::cheapest(costs, watch)? {
            return from_candidates(costs, &candidates, start, threads, watch, seed);
        }
    }
    let first = start(&[], watch)?;
    // Up to 3 cities, all tours cost the same.
    if costs.cities() <= 3 {
        return Ok(first);
    }
    let Some(xy) = costs.coordinates() else {
        return match Candidates::new(costs, watch)? {
            Some(candidates) => from_candidates(costs, &candidates, start, threads, watch, seed),
            None => Ok(first),
        };
    };
    let Some((prices, closest)) = city_prices(costs, xy, watch)? else {
        return Ok(first);
    };
    let priced = &Priced::new(costs, prices);
    let closest = move |city| closest.of(city).collect();
    match Candidates::starting_with(priced, closest, watch)? {
        Some(candidates) => from_candidates(priced, &candidates, start, threads, watch, seed),
        None => Ok(first),
    }
}

/// Starts [`full_search`] from the greedy tour for the edges of the `candidates`. With prices, that is much better than
/// the one for distances alone.
fn from_candidates<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    start: impl Fn(&[[u32; 2]], &Watch) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    seed: u64,
) -> Result<Vec<usize>, Error> {
    let mut edges = candidates.edges();
    if let Some(dummy) = costs.dummy_city() {
        edges.retain(|edge| !edge.contains(&(dummy as u32)));
    }
    let first = start(&edges, watch)?;
    let new_start =
        |watch: &mut Watch, random: &mut Random| start(&with_errors(costs, &edges, random), watch);
    let random = &mut Random(seed);
    full_search(costs, candidates, first, new_start, threads, watch, random)
}

/// The edges in the order they would have if each was [a little longer](LARGEST_ERROR).
pub(crate) fn with_errors<C: Costs>(
    costs: &C,
    edges: &[[u32; 2]],
    random: &mut Random,
) -> Vec<[u32; 2]> {
    let mut edges: Vec<_> = (edges.iter())
        .map(|&edge| {
            let [from, to] = edge.map(|city| city as usize);
            let scale = (costs.temperature_unit())
                .unwrap_or_else(|| costs.cost_without_prices(from, to).abs());
            let error = LARGEST_ERROR * random.unit() * scale;
            (costs.cost(from, to) + error, edge)
        })
        .collect();
    edges.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
    edges.into_iter().map(|(_, edge)| edge).collect()
}

/// The search for all kinds of costs, from the tour `first` on:
///
/// 1. The local search improves `first`, and as many tours from a `new_start` as there is time for.
/// 2. [Combining](combine_tours) them gives one that is better than all of them.
/// 3. [Kicks](Search::kick_and_cross) improve that one until the time is up.
pub(crate) fn full_search<C: Costs>(
    costs: &C,
    candidates: &Candidates,
    first: Vec<usize>,
    new_start: impl Fn(&mut Watch, &mut Random) -> Result<Vec<usize>, Error> + Sync,
    threads: usize,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let improved = |start, watch: &mut Watch| Search::improved(costs, candidates, start, watch);
    let began = watch.now();
    let (first, _) = improved(first, watch)?;
    let (cost, first) = (first.cost, first.order());
    if watch.time_is_up_now()? {
        return Ok(first);
    }
    let took = watch.now() - began;
    let new_tour = |watch: &mut Watch, random: &mut Random| {
        Ok(improved(new_start(watch, random)?, watch)?.0.order())
    };
    let start = (first.clone(), took);
    let best = combine_tours(costs, candidates, start, new_tour, threads, watch, random)?;
    let (mut search, cooling) = improved(best, watch)?;
    if search.cost > cost {
        search = Search::new(costs, candidates, first);
    }
    search.kick_and_cross(cooling, threads, watch, random)
}

/// Tells the other threads to end when this one panics. Otherwise the call would only end when their time is up.
struct AbandonOnPanic<'a>(&'a AtomicBool);

impl Drop for AbandonOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::Relaxed);
        }
    }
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
    /// The edges that the move being tried takes out, in the order it does so.
    removed: [Removed; MAX_EDGES],
    /// What the tour cost at the last [`keep`](Self::keep), without the locked edge, and apart from
    /// rounding errors. Prices only count if [`Costs::cost_without_prices`] does not know them. If the
    /// costs are [skewed](Costs::SKEWED), the [direction](Self::goes_backwards) of the tour counts.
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
            tour,
            long_edges: None,
            skews: RunningSums::default(),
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

    /// Kicks the tour until the time is up. Each thread does that with a copy of its own. After every round, all go
    /// on with the tour that [has the gains of all of them](cross_tours).
    pub(crate) fn kick_and_cross(
        self,
        cooling: Cooling,
        threads: usize,
        watch: &mut Watch,
        random: &mut Random,
    ) -> Result<Vec<usize>, Error> {
        let (costs, candidates) = (self.costs, self.candidates);
        let (limit, stop) = (watch.limit, watch.stop);
        let abandoned = &AtomicBool::new(false);
        let mut best = self.order();
        let mut kicks = 0;
        for until in LEFT_WHEN_CROSSING {
            if watch.time_is_up_now()? {
                break;
            }
            let done = |left| left <= until || abandoned.load(Ordering::Relaxed);
            let seed = random.next();
            let kicked = share_out(&mut vec![(); threads], threads, |(), number| {
                let _guard = AbandonOnPanic(abandoned);
                let mut search = Self::new(costs, candidates, best.clone());
                search.skip_local_search();
                let watch = &mut Watch::new(limit, stop);
                let random = &mut Random(seed.wrapping_add(number as u64));
                let kicks = search.run(cooling, kicks, done, watch, random)?;
                Ok(Some((kicks, search.order())))
            })?;
            let mut tours = vec![best];
            for (_, (made, tour)) in kicked {
                kicks = kicks.max(made);
                tours.push(tour);
            }
            best = cross_tours(costs, candidates, tours, watch, random)?;
        }
        Ok(best)
    }

    /// For a tour that is locally optimal already.
    pub(crate) fn skip_local_search(&mut self) {
        self.queue.clear();
        self.queued.fill(false);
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
        self.cost / self.queued.len() as f64
    }

    pub(crate) fn tour(&self) -> impl Iterator<Item = u32> {
        self.tour.order().iter().copied()
    }

    /// Lists the long edges of the tour for the route kicks. From here on, the list follows it.
    pub(crate) fn find_long_edges(&mut self) {
        if self.costs.coordinates().is_some() {
            let order = self.tour.order();
            self.long_edges = Some(LongEdges::new(self.costs, self.candidates, order));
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
            if route_kicks <= (now - began).mul_f64(ROUTE_KICK_SHARE) && self.route_kick(random) {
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
