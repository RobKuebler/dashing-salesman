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

/// Runs up to 100 price rounds, but only as many as fit into the share of the time budget that
/// begins at `began`.
pub(crate) fn best_prices(
    graph: &mut SparseGraph,
    began: Duration,
    watch: &mut Watch,
) -> Result<Vec<f64>, Error> {
    watch.look()?;
    let before = watch.elapsed;
    let mut rounds = PriceRounds::new(graph);
    watch.look()?;
    let after_first_tree = watch.elapsed;

    let mean_edge = rounds.mean_edge;
    let mut step = mean_edge;
    // If all cities are in one place, there is nothing to find, and all steps would be 0.
    if mean_edge <= 0.0 {
        return Ok(rounds.best);
    }
    for done in 0..ROUNDS {
        // The first tree says little about the time for the later ones, so it only counts as long
        // as there is no other.
        let per_round = match done {
            0 => after_first_tree - before,
            _ => (watch.elapsed - after_first_tree) / done as u32,
        };
        let left = match watch.limit {
            Limit::Kicks(_) => ROUNDS - done,
            Limit::Time { budget, .. } => {
                let end = began + budget.mul_f64(SHARE_OF_BUDGET);
                rounds_left(done, per_round, end.saturating_sub(watch.elapsed))
            }
        };
        if left == 0 {
            break;
        }
        if done > 0 {
            step *= (LAST_STEP * mean_edge / step).powf(1.0 / left as f64);
        }
        rounds.next(graph, step);
        watch.look()?;
    }
    Ok(rounds.best)
}

/// How many rounds are still to come, after `done` ones that took `per_round` each.
pub(crate) fn rounds_left(done: usize, per_round: Duration, time_left: Duration) -> usize {
    /// Choosing the closest cities afterwards takes about as long as this many rounds.
    const AFTERWARDS: usize = 2;
    let fit = time_left.div_duration_f64(per_round) as usize;
    fit.saturating_sub(AFTERWARDS).min(ROUNDS - done)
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
    best_value: f64,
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
        let tree = graph.cheapest_tree(&prices);
        Self {
            mean_edge: cost.unwrap_or(tree.value) / graph.cities as f64,
            // The degree at which a price stays as it is.
            degrees_before: vec![2; graph.cities],
            best: prices.clone(),
            best_value: tree.value,
            prices,
            tree,
        }
    }

    /// `step` is how far the price of a city moves for each edge too many or missing in the tree.
    pub(crate) fn next(&mut self, graph: &mut SparseGraph, step: f64) {
        if let Some(dummy) = graph.dummy {
            let degree = &mut self.tree.degrees[dummy];
            *degree = DUMMY_DEGREE.min(*degree);
        }
        let degrees = self.tree.degrees.iter().zip(&self.degrees_before);
        for (price, (&last, &before)) in self.prices.iter_mut().zip(degrees) {
            *price += step * (smoothed(last, before) - 2.0);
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
pub(crate) struct SparseGraph {
    cities: usize,
    edges: Vec<Edge>,
    /// The locked edge is part of every tree, and not among `edges`.
    locked: Option<[u32; 2]>,
    dummy: Option<usize>,
    /// Which trips the trees are closed for, see [`Tree::closing`]. Only the lower bound needs this.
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
    /// How many edges each city has in the tree, including `closing`.
    pub(crate) degrees: Vec<u32>,
    /// This and `link` say how the parts grew together: the first city of a part points to the one
    /// of the part that took it in. That may be a different edge than the one that joined them.
    pub(crate) up: Vec<u32>,
    /// The priced cost of the edge that joined them. It never falls on the way up.
    pub(crate) link: Vec<f64>,
    /// What every trip has on top of a spanning tree, if the graph is closed for trips, as the cities
    /// that get one more edge each.
    ///
    /// - A round trip is a path through all cities and one more edge. Whatever city one looks at, the
    ///   dearer one of its two edges can be that edge, and it costs at least as much as the second
    ///   cheapest edge there. So this is the dearest one among the second cheapest edges of all
    ///   cities.
    /// - A path has only one edge at its ends, so prices add less to it than to a round trip. These
    ///   are its ends, or the ones with the lowest prices if they are free.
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

    /// Adds an edge that is not in the graph yet.
    pub(crate) fn add<C: Costs>(&mut self, costs: &C, a: usize, b: usize) {
        let cost = costs.cost(a, b);
        self.edges.push(Edge {
            priced: cost,
            cost,
            ends: [a as u32, b as u32],
        });
    }

    pub(crate) fn cheapest_tree(&mut self, prices: &[f64]) -> Tree {
        for edge in &mut self.edges {
            let [a, b] = edge.ends.map(|city| prices[city as usize]);
            edge.priced = edge.cost + (a + b);
        }
        self.edges
            .sort_unstable_by(|a, b| a.priced.total_cmp(&b.priced));
        let mut tree = Tree {
            value: -2.0 * prices.iter().sum::<f64>(),
            degrees: vec![0; self.cities],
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
            let [mut small, mut large] = edge.ends.map(|city| tree.first_of_part(city));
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
            for city in edge.ends {
                tree.degrees[city as usize] += 1;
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
        let lowest = |other_than: Option<usize>| {
            (0..prices.len())
                .filter(|&city| Some(city) != other_than)
                .min_by(|&a, &b| prices[a].total_cmp(&prices[b]))
                .expect("paths have at least 2 cities")
        };
        let priced_ends = |ends: [usize; 2]| {
            let [a, b] = ends.map(|city| prices[city]);
            (ends.map(|city| city as u32), a + b)
        };
        let (ends, cost) = match endpoints {
            EndpointMode::RoundTrip => {
                let edge = self.last_second_edge();
                (edge.ends, edge.priced)
            }
            EndpointMode::FixedStartAndEnd { start, end } => priced_ends([start, end]),
            EndpointMode::FixedStart { start } => priced_ends([start, lowest(Some(start))]),
            EndpointMode::FreeEnds => {
                let first = lowest(None);
                priced_ends([first, lowest(Some(first))])
            }
        };
        tree.value += cost;
        for city in ends {
            tree.degrees[city as usize] += 1;
        }
        tree.closing = Some(ends);
    }

    /// The first edge, in sorted order, after which every city has two.
    fn last_second_edge(&self) -> &Edge {
        let mut degrees = vec![0u8; self.cities];
        let mut waiting = self.cities;
        for edge in &self.edges {
            for city in edge.ends {
                let degree = &mut degrees[city as usize];
                if *degree < 2 {
                    *degree += 1;
                    waiting -= usize::from(*degree == 2);
                }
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
