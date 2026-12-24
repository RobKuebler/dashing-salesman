//! The search behind the exact solve. It splits the tours into parts, by whether they contain an edge or
//! not, and drops a part once its lower bound shows that it holds no better tour than the incumbent.
//!
//! Edges are free, required or excluded, and excluded ones are taken out of the list. Costs never change.
//!
//! A path is searched as the round trip that [`Path`](crate::path::Path) describes. Its locked edge is
//! required from the start and costs nothing, and neither do the edges of the dummy city. So the bounds
//! are those of the path itself.

use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use crate::costs::Costs;
use crate::error::{Error, check_stop};
use crate::instance::EndpointMode;
use crate::lower_bound::{Check, Proof, rounding_margin};
use crate::one_tree::{Edge, OneTree};
use crate::trip::Trip;

/// With fractional costs, a tour counts as better if it is cheaper by more than this share.
const TOLERANCE: f64 = 1e-9;
/// Below this, `f64` adds up whole numbers exactly.
const EXACT_BELOW: f64 = (1u64 << 53) as f64;
/// How many edges all open parts may hold together, at 4 bytes each.
const MOST_OPEN_EDGES: usize = 125_000_000;
/// How many edges to try before choosing the one to branch on.
const TRIALS: usize = 5;
/// How often to exclude and require edges in a part, as long as that changes anything.
const REPEATS: usize = 2;
/// How much of each price move goes by the 1-tree before the last one.
const MOMENTUM: f64 = 0.3;
/// A price move aims at a bound that is higher by at most this many times the cost of the 1-tree.
/// Otherwise an incumbent with missing connections would make the prices huge.
const HIGHEST_AIM: f64 = 2.0;
/// An ascent ends when its steps have shrunk to this share.
const LAST_STEP: f64 = 1e-3;

/// How to look for better prices.
#[derive(Clone, Copy)]
struct Ascent {
    rounds: usize,
    /// The first step, compared with one that would reach the incumbent's cost if the 1-tree stayed the
    /// same.
    step: f64,
    /// After this many rounds without a better bound, the steps are halved.
    patience: usize,
}

const AT_ROOT: Ascent = Ascent {
    rounds: 10_000,
    step: 1.0,
    patience: 100,
};
const IN_PART: Ascent = Ascent {
    rounds: 30,
    step: 0.5,
    patience: 5,
};
const IN_TRIAL: Ascent = Ascent {
    rounds: 10,
    ..IN_PART
};

/// When to give up on a proof.
#[derive(Clone, Copy)]
pub(crate) struct Until {
    pub(crate) began: Instant,
    pub(crate) budget: Duration,
    /// How many parts to split at most. Only tests limit this.
    pub(crate) parts: usize,
}

pub(crate) struct Outcome {
    pub(crate) best: Trip,
    pub(crate) lower_bound: f64,
    pub(crate) proven: bool,
}

/// What the tours of the search stand for.
pub(crate) struct Ends {
    pub(crate) mode: EndpointMode,
    /// The locked edge of a path, if it has one, and the dummy city.
    pub(crate) locked: Option<[usize; 2]>,
    pub(crate) dummy: Option<usize>,
}

/// All tours that contain the required ones of these edges and otherwise only the others.
#[derive(Clone)]
struct Part {
    edges: Vec<Edge>,
    /// None of them that is better than the incumbent costs less than this.
    bound: f64,
}

/// A part that has to wait. There are never more of these than cities: each is the other side of a part
/// that is still being worked on, where one more edge is required.
struct OpenPart {
    /// Twice the number of each edge, plus 1 if it is required.
    edges: Vec<u32>,
    bound: f64,
}

impl Part {
    fn put_aside(&self) -> OpenPart {
        let edges = self.edges.iter();
        OpenPart {
            edges: edges
                .map(|edge| 2 * edge.number + u32::from(edge.required))
                .collect(),
            bound: self.bound,
        }
    }
}

impl OpenPart {
    /// `list` holds all edges of the root.
    fn take_up(self, list: &[Edge]) -> Part {
        let edges = self.edges.into_iter().map(|edge| Edge {
            required: edge % 2 == 1,
            ..list[edge as usize / 2]
        });
        Part {
            edges: edges.collect(),
            bound: self.bound,
        }
    }
}

struct Solver<'a, const SYMMETRIC: bool> {
    ends: Ends,
    /// Turns an order from the search into the trip it stands for.
    trip: &'a dyn Fn(Vec<usize>) -> Trip,
    until: Until,
    stop: &'a AtomicBool,
    /// The incumbent.
    best: Trip,
    /// Whether all costs are whole numbers.
    whole_costs: bool,
    /// Whether a tour has to be cheaper by at least 1 to be better, instead of by [`TOLERANCE`].
    whole: bool,
    tree: OneTree<SYMMETRIC>,
    /// From the last part that was worked on.
    prices: Vec<f64>,
    /// How many 1-trees [`Edge::seen`] is about.
    counted_trees: usize,
}

/// Looks for a better trip than `start` until none can exist or it has to give up. The tours it searches
/// need at least 3 cities, counting the dummy city.
///
/// `check` may number the cities differently, and so do `ends`. `trip` turns one of the tours into a
/// trip.
pub(crate) fn branch_and_bound<K: Check, const SYMMETRIC: bool>(
    check: &K,
    ends: Ends,
    trip: &dyn Fn(Vec<usize>) -> Trip,
    start: Trip,
    until: Until,
) -> Result<Outcome, Error> {
    // A const parameter cannot come from `K` itself.
    const { assert!(SYMMETRIC == K::Costs::SYMMETRIC) };
    let endpoints = ends.mode;
    let cities = check.costs().cities() + usize::from(ends.dummy.is_some());
    let mut solver = Solver::<SYMMETRIC> {
        ends,
        trip,
        until,
        stop: check.stop(),
        best: start,
        whole_costs: check.whole(),
        whole: false,
        tree: OneTree::new(cities),
        prices: Vec::new(),
        counted_trees: 0,
    };
    // The first check of all pairs comes before the first look at the clock. The second one takes about
    // as long, and has to fit in as well.
    let before = until.began.elapsed();
    let mut reserve = None;
    let mut time_is_up = || {
        let now = until.began.elapsed();
        now + *reserve.get_or_insert(now - before) >= until.budget
    };
    let mut proof = check.prove(endpoints, &mut time_is_up)?;
    loop {
        solver.whole = solver.all_whole();
        let outcome = solver.run(check, &mut proof)?;
        if let Some((lower_bound, proven)) = outcome {
            // A better tour can mean that a stronger proof is possible now.
            if !proven || solver.whole == solver.all_whole() {
                return Ok(Outcome {
                    best: solver.best,
                    lower_bound,
                    proven,
                });
            }
        }
        // Prices for a short list can be better or worse for all edges.
        let mut prices = std::mem::take(&mut solver.prices);
        if !prices.is_empty() {
            if solver.ends.dummy.is_some() {
                let real = prices.chunks_exact(cities);
                prices = real
                    .flat_map(|prices| &prices[..cities - 1])
                    .copied()
                    .collect();
            }
            let bound = check.bound(&mut proof.graph, endpoints, &prices)?;
            if bound >= proof.bound {
                (proof.bound, proof.prices) = (bound, prices);
            }
        }
    }
}

impl<const SYMMETRIC: bool> Solver<'_, SYMMETRIC> {
    /// Whether every better tour than the incumbent costs a whole number that is calculated exactly.
    fn all_whole(&self) -> bool {
        self.whole_costs && self.best.cost < EXACT_BELOW
    }

    /// No tour that costs at least this much is better than the incumbent.
    fn goal(&self) -> f64 {
        if self.whole {
            self.best.cost
        } else {
            self.best.cost - TOLERANCE * self.best.cost
        }
    }

    /// What tours with this lower bound cost at least.
    fn rounded_up(&self, bound: f64) -> f64 {
        if self.whole { bound.ceil() } else { bound }
    }

    /// Whether no tour with this lower bound is better than the incumbent.
    fn rules_out(&self, bound: f64) -> bool {
        self.rounded_up(bound) >= self.goal()
    }

    /// If an edge replaces another one in a tree with this bound, the function returned here says for
    /// the key of the one that goes above which key that rules out every better tour.
    ///
    /// Every tour with the new edge costs at least `bound` + new key - old key, apart from rounding. So
    /// the difference has to be more than `slack`. How large rounding errors can be is explained at
    /// [`Check::close`]. Exchanging the edges at most doubles `size` there and adds |new key|. The part of
    /// the margin in `bound` has room for twice the `size`, so only |new key| needs more. If the new key
    /// is larger than the old one by `slack` + `extra`, it is at most |old key| + `slack` + `extra`. So
    /// `extra` is enough from a bit more than `rounding_margin` * (`slack` + |old key|) on.
    ///
    /// The same holds if two arcs replace two others, with the sums of their keys. `size` at most doubles
    /// then as well, because the ends of both arcs have different prices, which are all part of it.
    fn limit(&self, bound: f64) -> impl Fn(f64) -> f64 + use<SYMMETRIC> {
        // With whole numbers, the bound has to be more than the next lower one.
        let slack = if self.whole {
            self.best.cost - 1.0 - bound
        } else {
            self.goal() - bound
        };
        let margin = 4.0 * rounding_margin(self.tree.cities());
        move |old_key: f64| {
            // Without a bound, nothing can be ruled out.
            if slack == f64::INFINITY {
                return slack;
            }
            old_key + slack + margin * (slack + old_key.abs())
        }
    }

    fn time_is_up(&self) -> Result<bool, Error> {
        check_stop(self.stop)?;
        Ok(self.until.began.elapsed() >= self.until.budget)
    }

    /// Searches from the root on. Returns a lower bound for all tours and whether that is a proof, or
    /// `None` if a much better tour makes it worth starting over. `prices` are then those of the root.
    fn run<K: Check>(
        &mut self,
        check: &K,
        proof: &mut Proof,
    ) -> Result<Option<(f64, bool)>, Error> {
        self.prices.clear();
        if self.rules_out(proof.bound) {
            return Ok(Some((self.goal().max(proof.bound), true)));
        }
        let Some(list) = self.useful_edges(check, proof)? else {
            return Ok(Some((proof.bound.min(self.goal()), false)));
        };
        let first_cost = self.best.cost;
        let mut root = Part {
            edges: list.clone(),
            bound: proof.bound,
        };
        // A 1-tree could ignore the locked edge as long as others can take its place. Without a locked
        // edge, there is nothing to conclude yet.
        if self.ends.locked.is_some()
            && draw_conclusions::<SYMMETRIC>(&mut root.edges, self.tree.cities()).is_none()
        {
            return Ok(Some((self.goal().max(proof.bound), true)));
        }
        self.prices = self.first_prices(proof);
        let mut open = Vec::new();
        if self.ascend_from_last(&mut root, AT_ROOT)? {
            open.push(root.put_aside());
        }
        let at_root = self.prices.clone();
        while let Some(next) = open.pop() {
            if self.rules_out(next.bound) {
                continue;
            }
            if self.time_is_up()? || self.until.parts == 0 {
                open.push(next);
                break;
            }
            // Far more edges can go now.
            let gap_halved = self.best.cost - root.bound < 0.5 * (first_cost - root.bound);
            if gap_halved || self.whole != self.all_whole() {
                self.prices = at_root;
                return Ok(None);
            }
            self.until.parts -= 1;
            let parts = self.split(next.take_up(&list))?;
            open.extend(parts.iter().map(Part::put_aside));
        }
        // Whatever is not in an open part was ruled out.
        let bounds = open.iter().map(|part| self.rounded_up(part.bound));
        let lowest = bounds.fold(self.goal(), f64::min);
        Ok(Some((lowest.max(proof.bound), open.is_empty())))
    }

    /// The prices of the root, and those of the dummy city. These are just high enough for no other edge
    /// of the cheapest spanning tree to be dearer than those of the dummy city. So the tree of the real
    /// cities stays the same, and the bound with it.
    fn first_prices(&self, proof: &mut Proof) -> Vec<f64> {
        let prices = &proof.prices;
        let Some(real_cities) = self.ends.dummy else {
            return prices.clone();
        };
        let tree = proof.graph.cheapest_tree(prices);
        let links = tree.link.into_iter().filter(|cost| cost.is_finite());
        let dearest = links.fold(f64::NEG_INFINITY, f64::max);
        let with_dummy = |kind: &[f64], at_other_end: &[f64]| {
            let lowest = at_other_end.iter().copied().fold(f64::INFINITY, f64::min);
            [kind, &[dearest - lowest]].concat()
        };
        let (leaving, entering) = prices.split_at(real_cities);
        if SYMMETRIC {
            with_dummy(leaving, leaving)
        } else {
            [with_dummy(leaving, entering), with_dummy(entering, leaving)].concat()
        }
    }

    /// All edges that a better tour could contain, or `None` if there are too many of them.
    ///
    /// Without rounding, the bound is the priced cost of the cheapest tree plus that of the second
    /// cheapest edge at one city. A tour has two edges at that city, and without the dearer one, it is a
    /// tree. If this tree contains a certain other edge, it costs more by at least the difference
    /// between that edge and the dearest one between its ends in the cheapest tree. If the dearer edge
    /// is itself the one in question, the tour costs more by the difference to the second cheapest edge.
    /// The same goes for the two arcs of a tour at that city, with the dearer one of the cheapest two on
    /// which a tour could pass through it.
    ///
    /// A path is itself a spanning tree of the real cities, so there is no such exception. The edges that
    /// only its tour has are added to the list, whether a better tour could contain them or not.
    fn useful_edges<K: Check>(
        &self,
        check: &K,
        proof: &mut Proof,
    ) -> Result<Option<Vec<Edge>>, Error> {
        let (costs, prices) = (check.costs(), &proof.prices);
        // Without the dummy city.
        let cities = costs.cities();
        let most = MOST_OPEN_EDGES / self.tree.cities();
        // Where the prices for entering begin.
        let entering = prices.len() - cities;
        let tree = proof.graph.cheapest_tree(prices);
        let closed = check.close(&tree, self.ends.mode, prices);
        let limit = self.limit(closed.value);
        let Some(mut pairs) = check.cheap_edges(&tree, prices, &limit, most)? else {
            return Ok(None);
        };
        if let Some((city, second)) = closed.at {
            for other in (0..cities).filter(|&other| other != city) {
                for [from, to] in [[city, other], [other, city]] {
                    let key = costs.cost(from, to) + (prices[from] + prices[entering + to]);
                    if key <= limit(second) {
                        pairs.push([from as u32, to as u32]);
                    }
                }
            }
        }
        if SYMMETRIC {
            pairs.iter_mut().for_each(|pair| pair.sort_unstable());
        }
        pairs.sort_unstable();
        pairs.dedup();
        let cost = |[from, to]: [u32; 2]| costs.cost(from as usize, to as usize);
        let mut edges: Vec<_> = pairs
            .iter()
            .map(|&ends| (ends, cost(ends), false))
            .collect();
        if let Some(dummy) = self.ends.dummy {
            for city in 0..dummy as u32 {
                let both = [[city, dummy as u32], [dummy as u32, city]];
                let ways = if SYMMETRIC { &both[..1] } else { &both };
                edges.extend(ways.iter().map(|&ends| (ends, 0.0, false)));
            }
        }
        if let Some(locked) = self.ends.locked {
            edges.push((locked.map(|city| city as u32), 0.0, true));
        }
        if edges.len() > most {
            return Ok(None);
        }
        let edges = edges.into_iter().zip(0..);
        let edges = edges.map(|((ends, cost, required), number)| Edge {
            number,
            ends,
            cost,
            required,
            seen: 0,
            detour: f64::NEG_INFINITY,
        });
        Ok(Some(edges.collect()))
    }

    /// Splits a part in two, without and with some edge. Returns nothing if it holds no better tour, or
    /// none any more because it was found. If the time is up, returns the part with all that is known
    /// about it by then.
    fn split(&mut self, mut part: Part) -> Result<Vec<Part>, Error> {
        let cities = self.tree.cities();
        let mut repeats = 0;
        loop {
            if !self.ascend_from_last(&mut part, IN_PART)? {
                return Ok(Vec::new());
            }
            // The only tour that is left was looked at in the ascent.
            if part.edges.len() == cities {
                return Ok(Vec::new());
            }
            let Some(bound) = self.tree.build(&part.edges, &self.prices) else {
                return Ok(Vec::new());
            };
            if self.rules_out(bound) {
                return Ok(Vec::new());
            }
            let changed = self.tree.settle(&mut part.edges, self.limit(bound));
            let Some(more) = draw_conclusions::<SYMMETRIC>(&mut part.edges, cities) else {
                return Ok(Vec::new());
            };
            repeats += 1;
            if part.edges.len() == cities || (changed + more > 0 && repeats < REPEATS) {
                continue;
            }
            if self.time_is_up()? {
                return Ok(vec![part]);
            }
            match self.try_edges(&part)? {
                Sides::None => return Ok(Vec::new()),
                Sides::One(side) => part = side,
                Sides::Both([with, without]) => return Ok(vec![without, with]),
            }
        }
    }

    /// Tries both sides of the most promising edges, and returns those of the one that raises both
    /// bounds most.
    fn try_edges(&mut self, part: &Part) -> Result<Sides, Error> {
        // Shutler's rule: the best edges are in about half of the last 1-trees.
        let trees = self.counted_trees.max(1) as f64;
        let rating = |place: usize| {
            let edge = &part.edges[place];
            ((f64::from(edge.seen) / trees - 0.5).abs(), -edge.detour)
        };
        let mut places: Vec<_> = (0..part.edges.len())
            .filter(|&place| !part.edges[place].required)
            .collect();
        places.sort_unstable_by(|&a, &b| {
            let (a, b) = (rating(a), rating(b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        let mut best = None;
        for place in places.into_iter().take(TRIALS) {
            let with = self.try_side(part, place, true)?;
            let without = self.try_side(part, place, false)?;
            match (with, without) {
                (None, None) => return Ok(Sides::None),
                (Some(side), None) | (None, Some(side)) => return Ok(Sides::One(side)),
                (Some(with), Some(without)) => {
                    let least = 1e-6 * self.best.cost;
                    let rise = |side: &Part| (side.bound - part.bound).max(least);
                    let score = rise(&with) * rise(&without);
                    if best.as_ref().is_none_or(|(highest, _)| score > *highest) {
                        best = Some((score, [with, without]));
                    }
                }
            }
        }
        let (_, sides) = best.expect("a part with several tours has a free edge");
        Ok(Sides::Both(sides))
    }

    /// The tours of `part` with or without an edge, unless none of them can be better.
    fn try_side(&mut self, part: &Part, place: usize, with: bool) -> Result<Option<Part>, Error> {
        let mut side = part.clone();
        if with {
            side.edges[place].required = true;
        } else {
            side.edges.remove(place);
        }
        if draw_conclusions::<SYMMETRIC>(&mut side.edges, self.tree.cities()).is_none() {
            return Ok(None);
        }
        let mut prices = self.prices.clone();
        let is_open = self.ascend(&mut side, &mut prices, IN_TRIAL)?;
        Ok(is_open.then_some(side))
    }

    fn ascend_from_last(&mut self, part: &mut Part, ascent: Ascent) -> Result<bool, Error> {
        let mut prices = std::mem::take(&mut self.prices);
        let is_open = self.ascend(part, &mut prices, ascent);
        self.prices = prices;
        is_open
    }

    /// Raises the bound of a part by moving the prices: up where the 1-tree has too many edges, and
    /// down where it has too few. Leaves the best prices in `prices`. Any tour that comes up becomes the
    /// incumbent if it is better.
    ///
    /// Returns whether the part can still hold a better tour.
    fn ascend(
        &mut self,
        part: &mut Part,
        prices: &mut [f64],
        ascent: Ascent,
    ) -> Result<bool, Error> {
        let Ascent {
            rounds,
            mut step,
            patience,
        } = ascent;
        let last_step = LAST_STEP * step;
        self.tree.load(&part.edges);
        part.edges.iter_mut().for_each(|edge| edge.seen = 0);
        self.counted_trees = 0;
        let mut highest = f64::NEG_INFINITY;
        let mut best = prices.to_vec();
        let mut before = vec![0.0; prices.len()];
        let mut without_gain = 0;
        let mut is_open = true;
        for round in 0..rounds {
            let Some(bound) = self.tree.build(&part.edges, prices) else {
                is_open = false;
                break;
            };
            let tour = self.tree.tour(&part.edges);
            let is_tour = tour.is_some();
            if let Some(order) = tour {
                debug_assert!(
                    self.tree.has_all_required(&part.edges),
                    "a tour without a required edge"
                );
                let trip = (self.trip)(order);
                if trip.cost < self.best.cost {
                    self.best = trip;
                }
            }
            if round >= rounds / 2 {
                self.counted_trees += 1;
                for edge in self.tree.chosen() {
                    part.edges[edge as usize].seen += 1;
                }
            }
            if bound > highest {
                highest = bound;
                best.copy_from_slice(prices);
                without_gain = 0;
            } else {
                without_gain += 1;
            }
            part.bound = part.bound.max(bound);
            if self.rules_out(part.bound) {
                is_open = false;
                break;
            }
            // Without a bound, there is no direction to go either.
            if is_tour || !bound.is_finite() || self.time_is_up()? {
                break;
            }
            if without_gain == patience {
                step /= 2.0;
                without_gain = 0;
                if step < last_step {
                    break;
                }
            }
            let chosen = self.tree.chosen();
            let cost: f64 = chosen.map(|edge| part.edges[edge as usize].cost).sum();
            let mut aim = self.best.cost - bound;
            if cost > 0.0 {
                aim = aim.min(HIGHEST_AIM * cost);
            }
            let too_many =
                |&degree: &u32| f64::from(degree) - f64::from(OneTree::<SYMMETRIC>::IN_TOURS);
            let degrees = &self.tree.degrees;
            let squares: f64 = degrees.iter().map(|d| too_many(d).powi(2)).sum();
            let step = step * aim / squares;
            for ((price, before), degree) in prices.iter_mut().zip(&mut before).zip(degrees) {
                let last = too_many(degree);
                *price += step * ((1.0 - MOMENTUM) * last + MOMENTUM * *before);
                *before = last;
            }
        }
        prices.copy_from_slice(&best);
        Ok(is_open)
    }
}

/// What is left after trying an edge.
enum Sides {
    None,
    One(Part),
    Both([Part; 2]),
}

/// Excludes edges that would close a cycle of required ones too early or be the third at a city, and
/// requires those at cities that have only two left, until nothing changes. In asymmetric instances, a
/// city has one arc that leaves it and one that enters it instead. Returns how many edges that were,
/// or `None` if no tour is left.
fn draw_conclusions<const SYMMETRIC: bool>(edges: &mut Vec<Edge>, cities: usize) -> Option<usize> {
    let in_tours = OneTree::<SYMMETRIC>::IN_TOURS;
    let mut total = 0;
    loop {
        // Has the same places as prices and degrees.
        let mut left = vec![0u32; OneTree::<SYMMETRIC>::KINDS * cities];
        let mut required = left.clone();
        // The cities that required edges join, as one group. Each points to another one of its group, or
        // to itself.
        let mut group: Vec<_> = (0..cities as u32).collect();
        let mut sizes = vec![1; cities];
        for edge in edges.iter() {
            let places = OneTree::<SYMMETRIC>::price_places(cities, edge);
            places.iter().for_each(|&place| left[place] += 1);
            if !edge.required {
                continue;
            }
            places.iter().for_each(|&place| required[place] += 1);
            let [a, b] = edge.ends.map(|city| first_of_group(&group, city));
            let (small, large) = if sizes[a] < sizes[b] { (a, b) } else { (b, a) };
            if small != large {
                group[small] = large as u32;
                sizes[large] += sizes[small];
            } else if sizes[large] < cities {
                return None;
            }
        }
        if left.iter().any(|&left| left < in_tours)
            || required.iter().any(|&required| required > in_tours)
        {
            return None;
        }
        let mut changed = 0;
        edges.retain_mut(|edge| {
            if edge.required {
                return true;
            }
            let [a, b] = OneTree::<SYMMETRIC>::price_places(cities, edge);
            let [group_a, group_b] = edge.ends.map(|city| first_of_group(&group, city));
            let closes_cycle = group_a == group_b && sizes[group_a] < cities;
            if closes_cycle || required[a] == in_tours || required[b] == in_tours {
                changed += 1;
                return false;
            }
            if left[a] == in_tours || left[b] == in_tours {
                edge.required = true;
                changed += 1;
            }
            true
        });
        if changed == 0 {
            return Some(total);
        }
        total += changed;
    }
}

fn first_of_group(group: &[u32], mut city: u32) -> usize {
    while group[city as usize] != city {
        city = group[city as usize];
    }
    city as usize
}
