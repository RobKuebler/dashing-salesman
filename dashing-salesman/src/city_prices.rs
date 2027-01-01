//! City prices: amounts per city that guide the search. A cheapest spanning tree with well chosen
//! prices looks much like a tour. Where too many of its edges meet, the price of the city goes up,
//! and where a branch ends, it goes down.

use std::time::Duration;

use crate::costs::Costs;
use crate::error::Error;
use crate::instance::EndpointMode;
use crate::kd_tree::{KdTree, QUADRANTS};
use crate::watch::{Limit, Watch};

/// How many of its nearest cities in each quadrant a city gets an edge to.
const PER_QUADRANT: usize = 3;
/// How many price rounds there are, unless the time runs out.
const ROUNDS: usize = 100;
/// Prices take at most this share of the time budget.
const SHARE_OF_BUDGET: f64 = 0.2;
/// How far the prices move in the last round, compared with the first.
const LAST_STEP: f64 = 0.01;
/// How much of a move goes by the last tree. The rest goes by the one before, so that prices swing
/// back and forth less.
const WEIGHT_OF_LAST_TREE: f64 = 0.7;
/// The price of the dummy city rises as if it had at most this many edges in the tree. Otherwise it
/// could jump too high to come back.
const DUMMY_DEGREE: u32 = 5;
/// How many edges of a city count in any case, see [`PriceRounds::limit_degrees`]. Fewer would help
/// instances with few clusters slightly more, but also change the bounds of most uniform ones.
const ALWAYS_COUNTED: u32 = 8;
/// How many cities [`Closest`] holds for each city.
const CLOSEST: usize = 5;
/// How many it holds for the dummy city.
const CLOSEST_TO_DUMMY: usize = 8;
/// Stands in where a city has fewer edges than that.
const NONE: u32 = u32::MAX;

/// Finds prices for an instance with coordinates, and the cities closest to each one under these
/// prices. Returns `None` if the time is up before that.
pub(crate) fn city_prices<C: Costs>(
    costs: &C,
    xy: &[[f64; 2]],
    watch: &mut Watch,
) -> Result<Option<(Vec<f64>, Closest)>, Error> {
    watch.look()?;
    let began = watch.elapsed;
    let Some(mut graph) = SparseGraph::around_each_city(costs, xy, watch)? else {
        return Ok(None);
    };
    let prices = best_prices(&mut graph, began, watch)?;
    let closest = graph.closest_to_tree(&prices);
    Ok(Some((prices, closest)))
}

/// Runs up to 100 price rounds from no prices, but only as many as fit into the share of the time
/// budget that begins at `began`.
pub(crate) fn best_prices(
    graph: &mut SparseGraph,
    began: Duration,
    watch: &mut Watch,
) -> Result<Vec<f64>, Error> {
    watch.look()?;
    let before = watch.elapsed;
    let rounds = PriceRounds::new(graph);
    let first_step = rounds.mean_edge;
    best_prices_from(graph, rounds, first_step, ROUNDS, [began, before], watch)
}

/// Runs up to `count` more rounds. The first one moves the prices by `first_step`. `began` is
/// when the share of the time budget starts to count, and `before` when building the tree in `rounds`
/// started, which tells how long a round takes.
pub(crate) fn best_prices_from(
    graph: &mut SparseGraph,
    mut rounds: PriceRounds,
    first_step: f64,
    count: usize,
    [began, before]: [Duration; 2],
    watch: &mut Watch,
) -> Result<Vec<f64>, Error> {
    watch.look()?;
    let after_first_tree = watch.elapsed;
    let mut step = first_step;
    // If all cities are in one place, there is nothing to find, and all steps would be 0.
    if first_step <= 0.0 {
        return Ok(rounds.best);
    }
    for done in 0..count {
        // The first tree says little about the time for the later ones, so it only counts as long
        // as there is no other.
        let per_round = match done {
            0 => after_first_tree - before,
            _ => (watch.elapsed - after_first_tree) / done as u32,
        };
        let left = match watch.limit {
            Limit::Kicks(_) => count - done,
            Limit::Time { budget, .. } => {
                let end = budget.min(began + budget.mul_f64(SHARE_OF_BUDGET));
                rounds_left(count - done, per_round, end.saturating_sub(watch.elapsed))
            }
        };
        if left == 0 {
            break;
        }
        if done > 0 {
            step *= (LAST_STEP * first_step / step).powf(1.0 / left as f64);
        }
        rounds.next(graph, step);
        watch.look()?;
    }
    Ok(rounds.best)
}

/// How many of the `planned` rounds are still to come, if each takes `per_round`.
pub(crate) fn rounds_left(planned: usize, per_round: Duration, time_left: Duration) -> usize {
    /// Choosing the closest cities afterwards takes about as long as this many rounds. In a matrix it
    /// takes longer, but the budget may be overrun there.
    const AFTERWARDS: usize = 2;
    let fit = time_left.div_duration_f64(per_round) as usize;
    fit.saturating_sub(AFTERWARDS).min(planned)
}

/// Shifts the prices for leaving and entering an asymmetric instance's cities so that both have the
/// same mean. That changes nothing about any tour, path or tree, but keeps the prices small.
pub(crate) fn center(prices: &mut [f64]) {
    let (leaving, entering) = prices.split_at_mut(prices.len() / 2);
    let difference = leaving.iter().sum::<f64>() - entering.iter().sum::<f64>();
    let shift = difference / (2 * leaving.len()) as f64;
    leaving.iter_mut().for_each(|price| *price -= shift);
    entering.iter_mut().for_each(|price| *price += shift);
}

/// Improves the prices round by round. Each one moves them and builds the next tree.
pub(crate) struct PriceRounds {
    /// The prices of `tree`.
    pub(crate) prices: Vec<f64>,
    pub(crate) tree: Tree,
    /// What an edge of the first tree costs on average, without the locked edge and those of the
    /// dummy city.
    pub(crate) mean_edge: f64,
    pub(crate) degrees_before: Vec<u32>,
    /// The prices of the tree with the highest value so far.
    pub(crate) best: Vec<f64>,
    pub(crate) best_value: f64,
    /// How many edges of each city in the next tree count at most, if there is a limit.
    highest_degrees: Option<Vec<u32>>,
}

impl PriceRounds {
    /// Builds the first tree. No city has a price yet, except for the dummy city.
    pub(crate) fn new(graph: &mut SparseGraph) -> Self {
        let mut prices = vec![0.0; graph.cities];
        let mut cost = None;
        if let Some(dummy) = graph.dummy {
            // Its edges are free, so without a price it would be joined to every city. If it is too
            // dear for that, the other edges make up the tree of the real cities.
            prices[dummy] = f64::INFINITY;
            let link = graph.cheapest_tree(&prices).link.into_iter();
            let real: Vec<_> = link.filter(|cost| cost.is_finite()).collect();
            prices[dummy] = real.iter().copied().fold(0.0, f64::max);
            cost = Some(real.iter().sum::<f64>());
        }
        let mut rounds = Self::starting_from(graph, prices);
        if let Some(cost) = cost {
            rounds.mean_edge = cost / graph.cities as f64;
        }
        rounds
    }

    pub(crate) fn starting_from(graph: &mut SparseGraph, prices: Vec<f64>) -> Self {
        let tree = graph.cheapest_tree(&prices);
        Self {
            mean_edge: tree.value / graph.cities as f64,
            // The degree at which a price stays as it is.
            degrees_before: vec![graph.degree_in_tours(); prices.len()],
            best: prices.clone(),
            best_value: tree.value,
            highest_degrees: None,
            prices,
            tree,
        }
    }

    /// From the second round on, a city's edges in the tree only count up to a limit that can double
    /// from tree to tree.
    ///
    /// The steps of whole clusters can overshoot. For a round or two, hundreds of edges between two
    /// clusters may then meet at one city. Without a limit, its price would jump too high to come back
    /// in the rounds left. But if a city is cheap to reach from everywhere, it has that many edges in
    /// one tree after the other, and its price has to rise fast.
    pub(crate) fn limit_degrees(&mut self) {
        // No cluster has moved before the first round.
        self.highest_degrees = Some(vec![u32::MAX; self.prices.len()]);
    }

    /// `step` is how far the price of a city moves for each edge too many or missing in the tree.
    pub(crate) fn next(&mut self, graph: &mut SparseGraph, step: f64) {
        if let Some(dummy) = graph.dummy {
            let degree = &mut self.tree.degrees[dummy];
            *degree = DUMMY_DEGREE.min(*degree);
        }
        if let Some(limits) = &mut self.highest_degrees {
            for (degree, limit) in self.tree.degrees.iter_mut().zip(limits) {
                *degree = (*degree).min(*limit);
                *limit = ALWAYS_COUNTED.max(2 * *degree);
            }
        }
        let in_tours = f64::from(graph.degree_in_tours());
        let degrees = self.tree.degrees.iter().zip(&self.degrees_before);
        for (price, (&last, &before)) in self.prices.iter_mut().zip(degrees) {
            *price += step * (smoothed(last, before) - in_tours);
        }
        if graph.has_directions() {
            // Otherwise the two kinds of prices could drift apart without end.
            center(&mut self.prices);
        }
        let tree = graph.cheapest_tree(&self.prices);
        self.degrees_before = std::mem::replace(&mut self.tree, tree).degrees;
        if self.tree.value > self.best_value {
            self.best_value = self.tree.value;
            self.best.copy_from_slice(&self.prices);
        }
    }

    /// Goes back to the best prices, after edges were added to the graph. Values from before cannot
    /// be compared with later ones.
    pub(crate) fn go_on_from_best(&mut self, graph: &mut SparseGraph) {
        self.prices.copy_from_slice(&self.best);
        self.tree = graph.cheapest_tree(&self.prices);
        self.best_value = self.tree.value;
    }
}

/// The degree of a city that its price goes by.
#[inline]
pub(crate) fn smoothed(last: u32, before: u32) -> f64 {
    WEIGHT_OF_LAST_TREE * f64::from(last) + (1.0 - WEIGHT_OF_LAST_TREE) * f64::from(before)
}

/// A few edges per city, instead of all pairs.
///
/// If the instance is asymmetric, leaving and entering a city have separate prices. Then there are
/// twice as many prices as cities, first those for leaving. Degrees are counted separately too, in
/// the same order. An edge from `a` to `b` then has the ends `a` and `b` + number of cities. So an
/// end always says which price and which degree is meant.
pub(crate) struct SparseGraph {
    cities: usize,
    /// The end of an edge into city 0: the number of cities if leaving and entering are separate, or
    /// 0 if not.
    entering: u32,
    edges: Vec<Edge>,
    /// The locked edge is part of every tree, and not among `edges`.
    locked: Option<[u32; 2]>,
    dummy: Option<usize>,
    /// Which trips the trees are closed for, see [`Tree::closing`]. The lower bound and
    /// asymmetric instances need this.
    closed_for: Option<EndpointMode>,
}

struct Edge {
    /// The cost with the prices of the last tree.
    priced: f64,
    cost: f64,
    ends: [u32; 2],
}

/// A cheapest spanning tree, or one for each part if the graph is not connected.
pub(crate) struct Tree {
    /// What the tree costs with prices, minus what the prices add to every tour. On a sparse graph,
    /// this is no lower bound.
    pub(crate) value: f64,
    /// How many edges each city has in the tree, including `closing`. An edge that joins two cities
    /// of an asymmetric instance leaves one and enters the other.
    pub(crate) degrees: Vec<u32>,
    /// This and `link` say how the parts grew together: the first city of a part points to the one
    /// of the part that took it in. That may be a different edge than the one that joined them.
    pub(crate) up: Vec<u32>,
    /// The priced cost of the edge that joined them. It never falls on the way up.
    pub(crate) link: Vec<f64>,
    /// What every trip has on top of a spanning tree, if the graph is closed for trips, as the ends
    /// that get one more edge each.
    ///
    /// - A round trip is a path through all cities and one more edge. Whatever city one looks at, the
    ///   dearer one of its two edges can be that edge, and it costs at least as much as the second
    ///   cheapest edge there. So this is the dearest one among the second cheapest edges of all
    ///   cities. In asymmetric instances, a tour enters the city from one city and leaves it to
    ///   another, so it takes the cheapest two such edges instead.
    /// - A path has only one edge at its ends, so prices add less to it than to a round trip. These
    ///   are its ends, or the ones with the lowest prices if they are free. In asymmetric instances,
    ///   it is the price for leaving the last city and the one for entering the first.
    pub(crate) closing: Option<[u32; 2]>,
}

/// For each city, the ones it would most likely be joined to in a good tour.
pub(crate) struct Closest {
    /// Without the dummy city.
    real: Vec<[u32; CLOSEST]>,
    dummy: [u32; CLOSEST_TO_DUMMY],
}

impl Closest {
    pub(crate) fn of(&self, city: usize) -> impl Iterator<Item = usize> {
        let found = self.real.get(city).map_or(&self.dummy[..], |row| &row[..]);
        let found = found.iter().take_while(|&&other| other != NONE);
        found.map(|&other| other as usize)
    }
}

impl SparseGraph {
    pub(crate) fn new(cities: usize) -> Self {
        Self {
            cities,
            entering: 0,
            edges: Vec::new(),
            locked: None,
            dummy: None,
            closed_for: None,
        }
    }

    /// Without edges yet. Its trees have [`Tree::closing`], and need at least 3 cities for round trips
    /// and 2 for paths.
    pub(crate) fn closed_for(endpoints: EndpointMode, cities: usize) -> Self {
        Self {
            closed_for: Some(endpoints),
            ..Self::new(cities)
        }
    }

    /// The same with separate prices for leaving and entering a city.
    pub(crate) fn with_directions(self) -> Self {
        Self {
            entering: self.cities as u32,
            ..self
        }
    }

    pub(crate) fn has_directions(&self) -> bool {
        self.entering > 0
    }

    /// How many edges a tour has at each city, or how many that leave it and how many that enter it.
    pub(crate) fn degree_in_tours(&self) -> u32 {
        if self.has_directions() { 1 } else { 2 }
    }

    /// The cities that an edge with these ends joins.
    #[inline]
    fn joined_by(&self, [a, b]: [u32; 2]) -> [u32; 2] {
        [a, b - self.entering]
    }

    /// How much dearer a further edge typically is than the cheapest one at a city, with prices. What
    /// every tour has to pay at a city does not count. Neither does the dearest tenth of the cities,
    /// so that a few missing connections change nothing.
    ///
    /// Zero if that gives nothing to go by.
    pub(crate) fn typical_detour(&self, prices: &[f64]) -> f64 {
        /// Up to which edge.
        const FURTHER: usize = 5;
        let mut cheapest = vec![[f64::INFINITY; FURTHER]; prices.len()];
        for edge in &self.edges {
            let [a, b] = edge.ends.map(|end| end as usize);
            let priced = edge.cost + (prices[a] + prices[b]);
            for end in [a, b] {
                let place = cheapest[end].partition_point(|&other| other <= priced);
                if place < FURTHER {
                    cheapest[end][place..].rotate_right(1);
                    cheapest[end][place] = priced;
                }
            }
        }
        let detours = cheapest
            .iter()
            .filter_map(|edges| {
                let last = edges.iter().rfind(|cost| cost.is_finite())?;
                Some(last - edges[0])
            })
            .collect();
        typical(detours)
    }

    /// How far the first price round of a matrix should move the prices. `mean_edge` is that of the
    /// tree with these prices. Zero if there is nothing to go by.
    ///
    /// Each of the two sizes can be far too large: the mean edge if it consists mostly of a share
    /// that every tour has to pay, and the detour if most cities have few connections and 1e9 for the
    /// others.
    pub(crate) fn first_step(&self, prices: &[f64], mean_edge: f64) -> f64 {
        // What should be 0 is about this large after adding and subtracting the prices.
        let rounding = 1e-15 * prices.iter().fold(0.0, |a: f64, b| a.max(b.abs()));
        let sizes = [self.typical_detour(prices), mean_edge].into_iter();
        let step = sizes.filter(|&size| size > rounding).reduce(f64::min);
        step.unwrap_or(0.0)
    }

    /// Without edges yet, but with the locked edge and the dummy city of `costs`.
    pub(crate) fn of<C: Costs>(costs: &C) -> Self {
        let locked = costs.locked_edge();
        Self {
            locked: locked.map(|edge| edge.map(|city| city as u32)),
            dummy: costs.dummy_city(),
            ..Self::new(costs.cities())
        }
    }

    /// The edges from every city to the nearest ones in each quadrant, and to the dummy city.
    /// Returns `None` if the time is up before that.
    pub(crate) fn around_each_city<C: Costs>(
        costs: &C,
        xy: &[[f64; 2]],
        watch: &mut Watch,
    ) -> Result<Option<Self>, Error> {
        let near = KdTree::new(xy);
        let mut graph = Self::of(costs);
        // Where the edges begin that each city added.
        let mut first = Vec::with_capacity(xy.len());
        for city in 0..xy.len() {
            if watch.time_is_up()? {
                return Ok(None);
            }
            first.push(graph.edges.len());
            for quadrant in QUADRANTS {
                for other in near.nearest(city, PER_QUADRANT, Some(quadrant)) {
                    // A city before this one may have added the same edge.
                    let added = other < city
                        && graph.edges[first[other]..first[other + 1]]
                            .iter()
                            .any(|edge| edge.ends[1] as usize == city);
                    if !added && !costs.is_locked(city, other) {
                        graph.add(costs, city, other);
                    }
                }
            }
        }
        if let Some(dummy) = graph.dummy {
            for city in (0..dummy).filter(|&city| !costs.is_locked(city, dummy)) {
                graph.add(costs, city, dummy);
            }
        }
        Ok(Some(graph))
    }

    /// Adds an edge that is not in the graph yet, from `a` to `b` if directions matter.
    pub(crate) fn add<C: Costs>(&mut self, costs: &C, a: usize, b: usize) {
        let cost = costs.cost(a, b);
        self.edges.push(Edge {
            priced: cost,
            cost,
            ends: [a as u32, b as u32 + self.entering],
        });
    }

    /// Leaves only the pairs of cities between which the graph has no edge yet.
    pub(crate) fn remove_known(&self, pairs: &mut Vec<[u32; 2]>) {
        let comparable = |[a, b]: [u32; 2]| {
            if self.has_directions() {
                [a, b]
            } else {
                [a.min(b), a.max(b)]
            }
        };
        let known = self.edges.iter();
        let mut known: Vec<_> = known
            .map(|edge| comparable(self.joined_by(edge.ends)))
            .collect();
        known.sort_unstable();
        pairs.retain(|&pair| known.binary_search(&comparable(pair)).is_err());
    }

    pub(crate) fn cheapest_tree(&mut self, prices: &[f64]) -> Tree {
        for edge in &mut self.edges {
            let [a, b] = edge.ends.map(|city| prices[city as usize]);
            edge.priced = edge.cost + (a + b);
        }
        self.edges
            .sort_unstable_by(|a, b| a.priced.total_cmp(&b.priced));
        let mut tree = Tree {
            value: -f64::from(self.degree_in_tours()) * prices.iter().sum::<f64>(),
            degrees: vec![0; prices.len()],
            up: (0..self.cities as u32).collect(),
            link: vec![f64::INFINITY; self.cities],
            closing: None,
        };
        let mut sizes = vec![1u32; self.cities];
        if let Some([a, b]) = self.locked {
            tree.up[a as usize] = b;
            // No other edge can take its place, so it never is the dearest one on the way.
            tree.link[a as usize] = f64::NEG_INFINITY;
            sizes[b as usize] = 2;
            for city in [a as usize, b as usize] {
                tree.degrees[city] = 1;
                // What the edge itself costs is the same for every tree, and left out.
                tree.value += prices[city];
            }
        }
        for edge in &self.edges {
            let [mut small, mut large] = self
                .joined_by(edge.ends)
                .map(|city| tree.first_of_part(city));
            if small == large {
                continue;
            }
            // The way up from any city then has at most log2(cities) steps.
            if sizes[small] > sizes[large] {
                (small, large) = (large, small);
            }
            tree.up[small] = large as u32;
            tree.link[small] = edge.priced;
            sizes[large] += sizes[small];
            for end in edge.ends {
                tree.degrees[end as usize] += 1;
            }
            tree.value += edge.priced;
        }
        if let Some(endpoints) = self.closed_for {
            self.close(&mut tree, endpoints, prices);
        }
        tree
    }

    /// Adds [`Tree::closing`]. The edges have to be sorted.
    fn close(&self, tree: &mut Tree, endpoints: EndpointMode, prices: &[f64]) {
        let (ends, cost) = match endpoints {
            EndpointMode::RoundTrip => {
                let edge = self.last_edge_to_close();
                (edge.ends, edge.priced)
            }
            _ => self.ends_of_path(endpoints, prices),
        };
        tree.value += cost;
        for end in ends {
            tree.degrees[end as usize] += 1;
        }
        tree.closing = Some(ends);
    }

    /// Where a path leaves out an edge, so that prices add the least to the others, and what the
    /// prices there add up to: at its last and its first city.
    pub(crate) fn ends_of_path(&self, endpoints: EndpointMode, prices: &[f64]) -> ([u32; 2], f64) {
        let first = self.entering as usize;
        let [leaving, entering] = [&prices[..self.cities], &prices[first..]];
        let lowest = |prices: &[f64], other_than: Option<usize>| {
            (0..self.cities)
                .filter(|&city| Some(city) != other_than)
                .min_by(|&a, &b| prices[a].total_cmp(&prices[b]))
                .expect("paths have at least 2 cities")
        };
        let sum = |[last, first]: [usize; 2]| leaving[last] + entering[first];
        let cities = match endpoints {
            EndpointMode::RoundTrip => unreachable!("tours have no ends"),
            EndpointMode::FixedStartAndEnd { start, end } => [end, start],
            EndpointMode::FixedStart { start } => [lowest(leaving, Some(start)), start],
            EndpointMode::FreeEnds => {
                // If one city has the lowest prices for both, it can only be one of the two ends.
                let last = lowest(leaving, None);
                let ends = [last, lowest(entering, Some(last))];
                let first = lowest(entering, None);
                let other = [lowest(leaving, Some(first)), first];
                if sum(other) < sum(ends) { other } else { ends }
            }
        };
        let [last, start] = cities.map(|city| city as u32);
        ([last, start + self.entering], sum(cities))
    }

    /// The first edge, in sorted order, after which a tour could pass through every city, as far as
    /// only the edges at that city matter: there are edges to two others, and with directions, one
    /// that enters from one city and one that leaves to another.
    fn last_edge_to_close(&self) -> &Edge {
        let mut others = vec![Others([NONE; 2]); self.cities];
        let mut waiting = self.cities;
        for edge in &self.edges {
            let [a, b] = self.joined_by(edge.ends);
            for (city, other, leaves) in [(a, b, true), (b, a, false)] {
                let others = &mut others[city as usize];
                let before = others.allow_a_tour();
                others.add(
                    other,
                    leaves || !self.has_directions(),
                    !leaves || !self.has_directions(),
                );
                waiting -= usize::from(others.allow_a_tour() && !before);
            }
            if waiting == 0 {
                return edge;
            }
        }
        self.edges.last().expect("there are at least 3 cities")
    }

    /// The 5 edges of each city that raise the cost of the cheapest tree least if it has to contain
    /// them (the smallest alpha).
    pub(crate) fn closest_to_tree(mut self, prices: &[f64]) -> Closest {
        let tree = self.cheapest_tree(prices);
        // An edge would replace the dearest one on the way between its ends in the tree.
        let mut edges = self.edges;
        for edge in &mut edges {
            edge.priced -= tree.dearest_between(edge.ends);
        }
        edges.sort_unstable_by(|a, b| {
            let by_extra_cost = a.priced.total_cmp(&b.priced);
            by_extra_cost.then(a.cost.total_cmp(&b.cost))
        });
        let mut closest = Closest {
            real: vec![[NONE; CLOSEST]; self.dummy.unwrap_or(self.cities)],
            dummy: [NONE; CLOSEST_TO_DUMMY],
        };
        for Edge { ends: [a, b], .. } in edges {
            for (city, other) in [(a, b), (b, a)] {
                // The dummy city becomes a candidate of the others in any case.
                if Some(other as usize) == self.dummy {
                    continue;
                }
                let found = match closest.real.get_mut(city as usize) {
                    Some(row) => &mut row[..],
                    None => &mut closest.dummy[..],
                };
                if let Some(free) = found.iter_mut().find(|free| **free == NONE) {
                    *free = other;
                }
            }
        }
        closest
    }
}

/// The mean without the dearest tenth, unless nothing is left then.
pub(crate) fn typical(mut detours: Vec<f64>) -> f64 {
    detours.sort_unstable_by(f64::total_cmp);
    let mean = |detours: &[f64]| detours.iter().sum::<f64>() / detours.len().max(1) as f64;
    let without_dearest = mean(&detours[..detours.len() * 9 / 10]);
    if without_dearest > 0.0 {
        without_dearest
    } else {
        mean(&detours)
    }
}

/// Which city one can go on to from another one, and which one can come from: [`NONE`], the only one,
/// or [`Self::SEVERAL`].
#[derive(Clone)]
struct Others([u32; 2]);

impl Others {
    const SEVERAL: u32 = u32::MAX - 1;

    fn add(&mut self, other: u32, leaves: bool, enters: bool) {
        for (seen, counts) in self.0.iter_mut().zip([leaves, enters]) {
            if counts {
                *seen = if *seen == NONE { other } else { Self::SEVERAL };
            }
        }
    }

    /// Whether a tour can come from one city and go on to a different one.
    fn allow_a_tour(&self) -> bool {
        let [to, from] = self.0;
        to != NONE && from != NONE && (to != from || to == Self::SEVERAL)
    }
}

impl Tree {
    /// The priced cost of the dearest edge on the way between two cities of the same part.
    fn dearest_between(&self, [mut a, mut b]: [u32; 2]) -> f64 {
        let mut dearest = f64::NEG_INFINITY;
        while a != b {
            if self.link[a as usize] > self.link[b as usize] {
                (a, b) = (b, a);
            }
            dearest = self.link[a as usize];
            a = self.up[a as usize];
        }
        dearest
    }

    fn first_of_part(&self, mut city: u32) -> usize {
        while self.up[city as usize] != city {
            city = self.up[city as usize];
        }
        city as usize
    }
}
