use std::ops::Range;
use std::sync::atomic::AtomicBool;

use crate::city_prices::{PriceRounds, SparseGraph, Tree, smoothed};
use crate::costs::{AnyCosts, Coordinates, Costs, Rounding};
use crate::error::{Error, check_stop};
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::kd_tree::{KdTree, PricedKdTree, QUADRANTS};

/// How many of its nearest cities a city gets an edge to in the sparse graph.
const NEAREST: usize = 8;
/// How many more of the nearest ones in each quadrant.
const PER_QUADRANT: usize = 2;
const ROUNDS: usize = 100;
/// By which factor the steps shrink from round to round. After all rounds, that makes 0.3%. It is
/// written out because calculating it could give a slightly different number on another machine.
const SHRINK: f64 = 0.943_563_673_557_572_3;
/// How fast the prices of whole clusters move, compared with those of single cities.
const CLUSTER_WEIGHT: f64 = 0.2;

impl Instance {
    /// Calculates a cost that no tour or path of this instance can beat. The same instance always
    /// gives the same result.
    ///
    /// It takes about 6 seconds per 100,000 cities. Even an optimal tour is typically 0.5 to 0.9%
    /// above the lower bound, on some instances more. If the cities lie along a line or in a long,
    /// narrow strip, the bound can be as low as half the optimum.
    ///
    /// Instances from a matrix do not work yet.
    pub fn lower_bound(&self, stop: &AtomicBool) -> Result<f64, Error> {
        check_stop(stop)?;
        match &self.costs {
            AnyCosts::Euclidean(costs) => lower_bound(costs, self.endpoints, stop),
            AnyCosts::Rounded(costs) => lower_bound(costs, self.endpoints, stop),
            AnyCosts::RoundedUp(costs) => lower_bound(costs, self.endpoints, stop),
            AnyCosts::Symmetric(_) | AnyCosts::Asymmetric(_) => Err(Error::Invalid(
                "lower_bound cannot handle instances from a matrix yet".into(),
            )),
        }
    }
}

fn lower_bound<R: Rounding>(
    costs: &Coordinates<R>,
    endpoints: EndpointMode,
    stop: &AtomicBool,
) -> Result<f64, Error> {
    match (costs.cities(), endpoints) {
        (1, _) => return Ok(0.0),
        (2, EndpointMode::RoundTrip) => return Ok(2.0 * costs.cost(0, 1)),
        _ => {}
    }
    // Cities with close places then have close numbers, which is faster.
    let order = along_hilbert_curve(&costs.xy);
    let costs = &costs.renumbered(&order);
    let near = &KdTree::new(&costs.xy);
    let check = Check { costs, near, stop };
    let endpoints = endpoints.renumbered(&order);
    let mut graph = SparseGraph::closed_for(endpoints, costs.cities());
    add_all(&mut graph, costs, pairs_nearby(near, costs.cities(), stop)?);

    // If the prices turn out bad, this bound can be the better one. It also joins the graph if it
    // consists of several parts.
    let without_prices = check.bound(&mut graph, endpoints, &vec![0.0; costs.cities()])?;
    let mut rounds = PriceRounds::new(&mut graph);
    let mut step = rounds.mean_edge;
    // If all cities are in one place, there is nothing to find, and all steps would be 0.
    if step <= 0.0 {
        return Ok(without_prices);
    }
    let clusters = Clusters::new(&rounds.tree);
    for round in 0..ROUNDS {
        check_stop(stop)?;
        if round == ROUNDS / 2 {
            // The other half can then adapt to edges that the graph lacks.
            let tree = graph.cheapest_tree(&rounds.best);
            add_all(&mut graph, costs, check.missing(&tree, &rounds.best)?);
            rounds.go_on_from_best(&mut graph);
        }
        let share = step / rounds.mean_edge;
        clusters.move_prices(&mut rounds, share);
        rounds.next(&mut graph, step);
        step *= SHRINK;
    }
    let with_prices = check.bound(&mut graph, endpoints, &rounds.best)?;
    Ok(without_prices.max(with_prices))
}

/// The edges for the sparse graph. Many appear twice.
fn pairs_nearby(near: &KdTree, cities: usize, stop: &AtomicBool) -> Result<Vec<[u32; 2]>, Error> {
    let mut pairs = Vec::new();
    for city in 0..cities {
        check_stop(stop)?;
        let mut found = near.nearest(city, NEAREST, None);
        for quadrant in QUADRANTS {
            found.extend(near.nearest(city, PER_QUADRANT, Some(quadrant)));
        }
        // With a million cities, leaving these for later would take much memory.
        found.sort_unstable();
        found.dedup();
        pairs.extend(found.into_iter().map(|other| [city as u32, other as u32]));
    }
    Ok(pairs)
}

/// Adds edges that the graph does not have yet. `pairs` may hold an edge more than once.
fn add_all<C: Costs>(graph: &mut SparseGraph, costs: &C, mut pairs: Vec<[u32; 2]>) {
    for pair in &mut pairs {
        pair.sort_unstable();
    }
    pairs.sort_unstable();
    pairs.dedup();
    for [a, b] in pairs {
        graph.add(costs, a as usize, b as usize);
    }
}

/// The cities of a tree, listed so that every part it grew from is one stretch.
///
/// Two parts are joined by letting the first city of one, with all that it took in before, point to
/// the first city of the other. So listing each city with everything that points to it, in the order
/// in which it joined, gives such a list.
struct PartList {
    cities: Vec<u32>,
    /// Where each city is in `cities`.
    places: Vec<u32>,
    /// How many cities the part of each city had when another one took it in, or at the end.
    sizes: Vec<u32>,
}

impl PartList {
    fn new(tree: &Tree) -> Self {
        const NONE: u32 = u32::MAX;
        let all = tree.up.len();
        let mut dearest_first: Vec<_> = (0..all as u32).collect();
        dearest_first
            .sort_unstable_by(|&a, &b| tree.link[b as usize].total_cmp(&tree.link[a as usize]));
        // For each city, the first one that points to it, and the next one that points to the same.
        let (mut first, mut next) = (vec![NONE; all], vec![NONE; all]);
        let mut waiting = Vec::new();
        for city in dearest_first {
            let up = tree.up[city as usize];
            if up == city {
                waiting.push(city);
            } else {
                next[city as usize] = first[up as usize];
                first[up as usize] = city;
            }
        }
        let mut cities = Vec::with_capacity(all);
        let mut places = vec![0; all];
        while let Some(city) = waiting.pop() {
            places[city as usize] = cities.len() as u32;
            cities.push(city);
            let after = [next[city as usize], first[city as usize]];
            waiting.extend(after.into_iter().filter(|&city| city != NONE));
        }
        let mut sizes = vec![1; all];
        for &city in cities.iter().rev() {
            let up = tree.up[city as usize];
            if up != city {
                sizes[up as usize] += sizes[city as usize];
            }
        }
        Self {
            cities,
            places,
            sizes,
        }
    }

    /// Where the part of `city` is in the list.
    fn stretch(&self, city: u32) -> Range<u32> {
        let first = self.places[city as usize];
        first..first + self.sizes[city as usize]
    }
}

/// Every part that the first tree grew from is priced like one big city, on top of the prices of its
/// cities. Otherwise the prices of clusters would take thousands of rounds to get where they belong.
struct Clusters {
    list: PartList,
    /// How far a part lies from the rest: how much dearer the edge that joined it is than the
    /// dearest one inside. This is large for real clusters only.
    parts: Vec<(f64, Range<u32>)>,
}

impl Clusters {
    fn new(tree: &Tree) -> Self {
        let list = PartList::new(tree);
        let link = |city: u32| tree.link[city as usize];
        let mut parts = Vec::new();
        for &city in &list.cities {
            let Range { start, end } = list.stretch(city);
            let mut dearest_inside = None;
            let mut add = |joined_by: f64, end: u32| {
                if let Some(inside) = dearest_inside.replace(joined_by) {
                    if joined_by > inside {
                        parts.push((joined_by - inside, start..end));
                    }
                }
            };
            // The part of `city` grew by one other part after the other.
            let mut place = start + 1;
            while place < end {
                let joined = list.cities[place as usize];
                add(link(joined), place);
                place = list.stretch(joined).end;
            }
            if tree.up[city as usize] != city {
                add(link(city), end);
            }
        }
        Self { list, parts }
    }

    /// Moves the price of all cities of a part together, by the degrees in the last tree. Meant for
    /// right before [`PriceRounds::next`]. `share` is how large the steps still are, compared with
    /// the first round.
    fn move_prices(&self, rounds: &mut PriceRounds, share: f64) {
        let cities = self.list.cities.iter().map(|&city| city as usize);
        // The edges too many of all cities before each place.
        let mut before = Vec::with_capacity(cities.len() + 1);
        let mut sum = 0.0;
        before.push(sum);
        for city in cities.clone() {
            sum += smoothed(rounds.tree.degrees[city], rounds.degrees_before[city]) - 2.0;
            before.push(sum);
        }
        // How much more the prices move from each place on than before it.
        let mut moves = vec![0.0; before.len()];
        for (distance, Range { start, end }) in &self.parts {
            let (start, end) = (*start as usize, *end as usize);
            // Without this limit, large areas that are no clusters would add up to huge steps.
            let degree = (before[end] - before[start]).clamp(-1.0, 1.0);
            let step = share * CLUSTER_WEIGHT * distance * degree;
            moves[start] += step;
            moves[end] -= step;
        }
        let mut step = 0.0;
        for (city, change) in cities.zip(moves) {
            step += change;
            rounds.prices[city] += step;
        }
    }
}

/// Turns trees on the sparse graph into lower bounds for the whole instance.
pub(crate) struct Check<'a, R> {
    pub(crate) costs: &'a Coordinates<R>,
    pub(crate) near: &'a KdTree,
    pub(crate) stop: &'a AtomicBool,
}

impl<R: Rounding> Check<'_, R> {
    /// Edges that are not in the graph and would make the tree cheaper. If there are none, no
    /// spanning tree of the instance is cheaper with these prices.
    ///
    /// Any two cities were in different parts until one edge joined these, which is also the dearest
    /// edge on the way between the two in the tree. So their own edge would have to be cheaper than
    /// that one. For each pair, this looks from the city in the part that was taken in, which is never
    /// the larger one. That takes at most cities * log2(cities) searches.
    ///
    /// If the graph is not connected, this also finds edges between its parts.
    pub(crate) fn missing(&self, tree: &Tree, prices: &[f64]) -> Result<Vec<[u32; 2]>, Error> {
        let list = PartList::new(tree);
        let near = PricedKdTree::new(self.near, prices, &list.places);
        let mut missing = Vec::new();
        for &first in &list.cities {
            let part = list.stretch(first);
            if part.len() == list.cities.len() {
                continue;
            }
            let joined_by = tree.link[first as usize];
            for &city in &list.cities[part.start as usize..part.end as usize] {
                check_stop(self.stop)?;
                let other = near.cheapest_edge::<R>(city as usize, part.clone(), joined_by);
                missing.extend(other.map(|other| [city, other as u32]));
            }
        }
        Ok(missing)
    }

    /// The lower bound that these prices give. Adds the edges to the graph that it lacks.
    pub(crate) fn bound(
        &self,
        graph: &mut SparseGraph,
        endpoints: EndpointMode,
        prices: &[f64],
    ) -> Result<f64, Error> {
        loop {
            check_stop(self.stop)?;
            let tree = graph.cheapest_tree(prices);
            let missing = self.missing(&tree, prices)?;
            if missing.is_empty() {
                return Ok(self.bound_from(&tree, endpoints, prices));
            }
            add_all(graph, self.costs, missing);
        }
    }

    /// The lower bound from a tree without [missing](Self::missing) edges.
    ///
    /// Without rounding, it would be the priced cost of the tree and of what closes it, minus twice
    /// the sum of the prices. Three things can make the calculated number too large. `size` is the
    /// cost of the chosen edges plus the sum of |price| * (edges at the city + 2), `eps` is 2^-52, and
    /// terms with `eps` squared are left out.
    ///
    /// 1. Priced costs are rounded. The tree is the cheapest one under exactly these rounded numbers,
    ///    because the check compares the same ones. So the edges of any trip can be paired with those of
    ///    the tree and its closing such that each is at least as dear, rounded. Rounding changes one
    ///    by at most `eps` * (cost + |price a| + |price b|). Over both sides, that makes at most
    ///    `eps` * (`size` + cost of the trip).
    /// 2. Adding up `cities` numbers one after the other is off by at most `cities` * `eps` / 2 times
    ///    the sum of their absolute values. The priced costs and twice the prices make up at most
    ///    `size`.
    /// 3. What other methods report as the cost of a trip is such a sum too, and at most
    ///    `cities` * `eps` / 2 times the cost of the trip too low.
    ///
    /// The margin is 16 * (`cities` + 1) * `eps` * `size`. That is more than all three together if the
    /// trip costs at most 20 times `size`. If it costs more, the bound is far below it anyway, because
    /// it is hardly above `size`.
    ///
    /// The costs themselves count as they are calculated, because that is what trips are made of.
    /// If they are whole numbers, so is the cost of every trip, and the bound may be rounded up.
    fn bound_from(&self, tree: &Tree, endpoints: EndpointMode, prices: &[f64]) -> f64 {
        let in_graph = tree.closing.expect("the graph is closed for trips");
        let (closing, ends) = match endpoints {
            // The graph may lack the second cheapest edge of a city, so this looks at all of them.
            EndpointMode::RoundTrip => {
                let [a, b] = in_graph.map(|city| self.second_cheapest_edge(city, prices));
                if a.0 >= b.0 { a } else { b }
            }
            _ => {
                let [a, b] = in_graph.map(|city| prices[city as usize]);
                (a + b, in_graph)
            }
        };
        let mut degrees = tree.degrees.clone();
        for city in in_graph {
            degrees[city as usize] -= 1;
        }
        for city in ends {
            degrees[city as usize] += 1;
        }

        // The city that all others joined has no edge of its own.
        let edges = tree.link.iter().filter(|cost| cost.is_finite());
        let priced = edges.sum::<f64>() + closing;
        let value = priced - 2.0 * prices.iter().sum::<f64>();

        let prices_and_degrees = || prices.iter().zip(degrees.iter().map(|&d| f64::from(d)));
        let cost = priced - prices_and_degrees().map(|(p, d)| p * d).sum::<f64>();
        let size = cost
            + prices_and_degrees()
                .map(|(p, d)| p.abs() * (d + 2.0))
                .sum::<f64>();
        let margin = 16.0 * (prices.len() + 1) as f64 * f64::EPSILON * size;
        let bound = value - margin;
        // Also turns -0 into 0.
        if bound <= 0.0 {
            0.0
        } else if R::WHOLE {
            bound.ceil()
        } else {
            bound
        }
    }

    /// The second cheapest edge at a city with prices, out of all edges there are, and what it costs.
    fn second_cheapest_edge(&self, city: u32, prices: &[f64]) -> (f64, [u32; 2]) {
        let mut cheapest = [(f64::INFINITY, city); 2];
        for other in (0..prices.len() as u32).filter(|&other| other != city) {
            let [a, b] = [city, other].map(|city| city as usize);
            let priced = self.costs.cost(a, b) + (prices[a] + prices[b]);
            if priced < cheapest[0].0 {
                cheapest = [(priced, other), cheapest[0]];
            } else if priced < cheapest[1].0 {
                cheapest[1] = (priced, other);
            }
        }
        let (priced, other) = cheapest[1];
        (priced, [city, other])
    }
}
