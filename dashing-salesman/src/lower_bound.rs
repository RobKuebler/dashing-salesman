use std::ops::Range;
use std::sync::atomic::AtomicBool;

use crate::city_prices::{PriceRounds, SparseGraph, Tree, smoothed};
use crate::costs::{AnyCosts, Coordinates, Costs, Rounding};
use crate::error::{Error, check_stop};
use crate::hilbert_curve::along_hilbert_curve;
use crate::instance::{EndpointMode, Instance};
use crate::kd_tree::{KdTree, PricedKdTree, QUADRANTS};
use crate::matrix_lower_bound::for_matrix;

/// How many of its nearest cities a city gets an edge to in the sparse graph.
const NEAREST: usize = 8;
/// How many more of the nearest ones in each quadrant.
const PER_QUADRANT: usize = 2;
const ROUNDS: usize = 100;
/// By which factor the steps shrink from round to round. After all rounds, that makes 0.3%. It is
/// written out because calculating it could give a slightly different number on another machine.
const SHRINK: f64 = 0.943_563_673_557_572_3;
/// Asymmetric instances gain much more from further rounds.
const ROUNDS_WITH_DIRECTIONS: usize = 1_000;
/// Also makes 0.3% after all rounds.
const SHRINK_WITH_DIRECTIONS: f64 = 0.994_207_697_455_527_6;
/// How often all pairs are checked: halfway and at the end, or 10 times.
pub(crate) const CHECKS: usize = 2;
const MORE_CHECKS: usize = 10;
/// If the last check takes away more than this share of the bound, the rounds start again.
const LARGEST_LOSS: f64 = 0.001;
/// How fast the prices of whole clusters move, compared with those of single cities.
const CLUSTER_WEIGHT: f64 = 0.2;

impl Instance {
    /// Calculates a cost that no tour or path of this instance can beat. The same instance always
    /// gives the same result.
    ///
    /// It takes about 6 seconds per 100,000 cities given as coordinates, and can take longer if they
    /// lie in clusters far apart. For a matrix, the time grows with the square of the number of
    /// cities, and asymmetric instances take longer. Even an optimal tour is typically 0.5 to 0.9%
    /// above the lower bound, on some instances more. If the cities lie along a line or in a long,
    /// narrow strip, the bound can be as low as half the optimum. With a matrix, it can be far too
    /// low if a few cities are much cheaper to reach than all others.
    ///
    /// At 10,000 cities, a symmetric matrix takes a few seconds on a laptop, and an asymmetric one up
    /// to about 40.
    ///
    /// Returns the bound. Setting `stop` from another thread ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] if `stop` was set.
    pub fn lower_bound(&self, stop: &AtomicBool) -> Result<f64, Error> {
        check_stop(stop)?;
        match &self.costs {
            AnyCosts::Euclidean(costs) => for_coordinates(costs, self.endpoints, stop),
            AnyCosts::Rounded(costs) => for_coordinates(costs, self.endpoints, stop),
            AnyCosts::RoundedUp(costs) => for_coordinates(costs, self.endpoints, stop),
            AnyCosts::Symmetric(costs) => for_matrix(costs, self.endpoints, stop),
            AnyCosts::Asymmetric(costs) => for_matrix(costs, self.endpoints, stop),
        }
    }
}

fn for_coordinates<R: Rounding>(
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
    let check = NearCheck { costs, near, stop };
    let proof = check.prove(endpoints.renumbered(&order), &mut || false)?;
    Ok(proof.bound)
}

/// A lower bound for the whole instance, and what it takes to calculate it again.
pub(crate) struct Proof {
    pub(crate) bound: f64,
    /// The prices that prove it, unless an assignment proves more.
    pub(crate) prices: Vec<f64>,
    /// Has all edges that the cheapest tree with these prices needs.
    pub(crate) graph: SparseGraph,
}

impl Proof {
    /// Takes the highest of several bounds, each with its prices.
    pub(crate) fn highest(
        bounds: impl IntoIterator<Item = (f64, Vec<f64>)>,
        graph: SparseGraph,
    ) -> Self {
        let highest = bounds.into_iter().max_by(|a, b| a.0.total_cmp(&b.0));
        let (bound, prices) = highest.expect("there is a bound");
        Self {
            bound,
            prices,
            graph,
        }
    }
}

/// The value on the graph after all price rounds, or after those until the time is up. Then the bound
/// that is left of it after the last check, with its prices. After each of the `checks`, the graph gets
/// edges that it lacks.
///
/// The first round moves the prices by `first_step`. If there is no such step or no time, value and
/// bound are 0 and the prices are those that `rounds` began with, so the caller has to have checked
/// these before.
pub(crate) fn improved<K: Check>(
    check: &K,
    graph: &mut SparseGraph,
    endpoints: EndpointMode,
    mut rounds: PriceRounds,
    first_step: f64,
    checks: usize,
    time_is_up: &mut dyn FnMut() -> bool,
) -> Result<(f64, (f64, Vec<f64>)), Error> {
    // If all cities are in one place or all costs are the same, there is nothing to find.
    if first_step <= 0.0 || time_is_up() {
        return Ok((0.0, (0.0, rounds.best)));
    }
    let (count, shrink) = if graph.has_directions() {
        (ROUNDS_WITH_DIRECTIONS, SHRINK_WITH_DIRECTIONS)
    } else {
        (ROUNDS, SHRINK)
    };
    let clusters = Clusters::new(&rounds.tree);
    let mut step = first_step;
    for round in 0..count {
        check_stop(check.stop())?;
        if time_is_up() {
            break;
        }
        if round > 0 && round % (count / checks) == 0 {
            // The other rounds can then adapt to edges that the graph lacks.
            let tree = graph.cheapest_tree(&rounds.best);
            add_all(graph, check.costs(), check.missing(&tree, &rounds.best)?);
            rounds.go_on_from_best(graph);
        }
        clusters.move_prices(&mut rounds, step / first_step);
        rounds.next(graph, step);
        step *= shrink;
    }
    let bound = check.bound(graph, endpoints, &rounds.best)?;
    Ok((rounds.best_value, (bound, rounds.best)))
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
pub(crate) fn add_all<C: Costs>(graph: &mut SparseGraph, costs: &C, mut pairs: Vec<[u32; 2]>) {
    if !graph.has_directions() {
        for pair in &mut pairs {
            pair.sort_unstable();
        }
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
pub(crate) struct PartList {
    pub(crate) cities: Vec<u32>,
    /// Where each city is in `cities`.
    places: Vec<u32>,
    /// How many cities the part of each city had when another one took it in, or at the end.
    sizes: Vec<u32>,
}

impl PartList {
    pub(crate) fn new(tree: &Tree) -> Self {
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
        let cities = self.list.cities.len();
        // Prices for leaving and for entering, if they are separate, are moved one after the other.
        let kinds = rounds.prices.len() / cities;
        for kind in 0..kinds {
            let ends = self.list.cities.iter();
            let ends = ends.map(|&city| kind * cities + city as usize);
            // The edges too many of all cities before each place.
            let mut before = Vec::with_capacity(cities + 1);
            let mut sum = 0.0;
            before.push(sum);
            for end in ends.clone() {
                sum += smoothed(rounds.tree.degrees[end], rounds.degrees_before[end])
                    - 2.0 / kinds as f64;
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
            for (end, change) in ends.zip(moves) {
                step += change;
                rounds.prices[end] += step;
            }
        }
    }
}

/// By which share of all numbers that went into it a bound may be too large because of rounding.
/// [`Check::close`] says why.
pub(crate) fn rounding_margin(cities: usize) -> f64 {
    16.0 * (cities + 1) as f64 * f64::EPSILON
}

/// A tree without [missing](Check::missing) edges, and what every trip has on top of it.
pub(crate) struct Closed {
    /// No trip costs less. May be below 0.
    pub(crate) value: f64,
    /// For round trips, the city whose second cheapest edge closes the tree, and what that edge costs
    /// with prices.
    pub(crate) at: Option<(usize, f64)>,
}

/// Turns trees on the sparse graph into lower bounds for the whole instance.
pub(crate) trait Check {
    type Costs: Costs;

    fn costs(&self) -> &Self::Costs;

    /// Whether all costs are whole numbers.
    fn whole(&self) -> bool;

    fn stop(&self) -> &AtomicBool;

    /// Edges that are not in the graph and would make the tree cheaper. If there are none, no
    /// spanning tree of the instance is cheaper with these prices.
    ///
    /// It need not name all of them, only at least one if there are any. It has to compare the
    /// numbers that [`SparseGraph::cheapest_tree`] works with, down to the last digit. If the graph is
    /// not connected, this also finds edges between its parts.
    fn missing(&self, tree: &Tree, prices: &[f64]) -> Result<Vec<[u32; 2]>, Error>;

    /// All edges that cost at most `limit(dearest)` with prices, where `dearest` is the dearest edge
    /// between their two ends in the tree, or `None` if there are more than `most`. The graph must not
    /// lack any edge, and `limit` must never fall.
    fn cheap_edges(
        &self,
        tree: &Tree,
        prices: &[f64],
        limit: &dyn Fn(f64) -> f64,
        most: usize,
    ) -> Result<Option<Vec<[u32; 2]>>, Error>;

    /// Finds good prices from nothing but the instance, and the lower bound they give. Checks all
    /// pairs at least once, even if the time is up from the beginning.
    ///
    /// Needs at least 3 cities for round trips and 2 for paths.
    fn prove(
        &self,
        endpoints: EndpointMode,
        time_is_up: &mut dyn FnMut() -> bool,
    ) -> Result<Proof, Error>;

    /// The lower bound that these prices give. Adds the edges to the graph that it lacks.
    fn bound(
        &self,
        graph: &mut SparseGraph,
        endpoints: EndpointMode,
        prices: &[f64],
    ) -> Result<f64, Error> {
        loop {
            check_stop(self.stop())?;
            let tree = graph.cheapest_tree(prices);
            let missing = self.missing(&tree, prices)?;
            if missing.is_empty() {
                let value = self.close(&tree, endpoints, prices).value;
                return Ok(match value > 0.0 {
                    // The costs themselves count as they are calculated, because that is what trips
                    // are made of. If they are whole numbers, so is the cost of every trip.
                    true if self.whole() => value.ceil(),
                    true => value,
                    false => 0.0,
                });
            }
            add_all(graph, self.costs(), missing);
        }
    }

    /// The lower bound from a tree without [missing](Self::missing) edges, before rounding up.
    ///
    /// Without rounding, it would be the priced cost of the tree and of what closes it, minus what the
    /// prices add to every tour. That is twice their sum, or once if leaving and entering a city have
    /// separate prices. In that case, "edges at the city" below means those that leave it for the one
    /// price, and those that enter it for the other.
    ///
    /// Three things can make the calculated number too large. `size` is the cost of the chosen edges
    /// plus the sum of |price| * (edges at the city + 2), `eps` is 2^-52, and terms with `eps` squared
    /// are left out.
    ///
    /// 1. Priced costs are rounded. The tree is the cheapest one under exactly these rounded numbers,
    ///    because the check compares the same ones. So the edges of any trip can be paired with those of
    ///    the tree and its closing such that each is at least as dear, rounded. Rounding changes one
    ///    by at most `eps` * (cost + |price a| + |price b|). Over both sides, that makes at most
    ///    `eps` * (`size` + cost of the trip).
    /// 2. Adding up `cities` numbers one after the other is off by at most `cities` * `eps` / 2 times
    ///    the sum of their absolute values, and twice that for separate prices. The priced costs and
    ///    what the prices add to a tour make up at most `size`.
    /// 3. What other methods report as the cost of a trip is such a sum too, and at most
    ///    `cities` * `eps` / 2 times the cost of the trip too low.
    ///
    /// The margin is 16 * (`cities` + 1) * `eps` * `size`. That is more than all three together if the
    /// trip costs at most 20 times `size`. If it costs more, the bound is far below it anyway, because
    /// it is hardly above `size`.
    fn close(&self, tree: &Tree, endpoints: EndpointMode, prices: &[f64]) -> Closed {
        let in_graph = tree.closing.expect("the graph is closed for trips");
        let cities = self.costs().cities();
        let (closing, ends, at) = match endpoints {
            // The graph may lack an edge that is cheaper here, so this looks at all of them.
            EndpointMode::RoundTrip => {
                let [a, b] = in_graph.map(|end| {
                    let city = end as usize % cities;
                    (self.edge_to_close(city, prices), city)
                });
                let ((cost, ends), city) = if a.0.0 >= b.0.0 { a } else { b };
                (cost, ends, Some((city, cost)))
            }
            _ => {
                let [a, b] = in_graph.map(|end| prices[end as usize]);
                (a + b, in_graph, None)
            }
        };
        let mut degrees = tree.degrees.clone();
        for end in in_graph {
            degrees[end as usize] -= 1;
        }
        for end in ends {
            degrees[end as usize] += 1;
        }

        // The city that all others joined has no edge of its own.
        let edges = tree.link.iter().filter(|cost| cost.is_finite());
        let priced = edges.sum::<f64>() + closing;
        let in_tours = if Self::Costs::SYMMETRIC { 2.0 } else { 1.0 };
        let value = priced - in_tours * prices.iter().sum::<f64>();

        let prices_and_degrees = || prices.iter().zip(degrees.iter().map(|&d| f64::from(d)));
        let cost = priced - prices_and_degrees().map(|(p, d)| p * d).sum::<f64>();
        let size = cost
            + prices_and_degrees()
                .map(|(p, d)| p.abs() * (d + 2.0))
                .sum::<f64>();
        let value = value - rounding_margin(cities) * size;
        Closed {
            // The largest possible costs can lead to infinite numbers.
            value: if value.is_finite() {
                value
            } else {
                f64::NEG_INFINITY
            },
            at,
        }
    }

    /// The dearer one of the two cheapest edges on which a tour could pass through a city, out of all
    /// edges there are: what it costs with prices, and its ends. In symmetric instances, this is the
    /// second cheapest edge at the city. See [`Tree::closing`].
    fn edge_to_close(&self, city: usize, prices: &[f64]) -> (f64, [u32; 2]) {
        let costs = self.costs();
        let cities = costs.cities();
        // Where the prices for entering begin.
        let entering = prices.len() - cities;
        let priced = |from: usize, to: usize| {
            let to_end = entering + to;
            let priced = costs.cost(from, to) + (prices[from] + prices[to_end]);
            (priced, [from as u32, to_end as u32])
        };
        // The two cheapest ones that leave the city, and the two that enter it.
        let mut cheapest = [[(f64::INFINITY, [0; 2]); 2]; 2];
        for other in (0..cities).filter(|&other| other != city) {
            let both = [priced(city, other), priced(other, city)];
            for (cheapest, edge) in cheapest.iter_mut().zip(both) {
                if edge.0 < cheapest[0].0 {
                    *cheapest = [edge, cheapest[0]];
                } else if edge.0 < cheapest[1].0 {
                    cheapest[1] = edge;
                }
            }
        }
        let [leaving, entering_it] = cheapest;
        let pairs = leaving
            .iter()
            .flat_map(|a| entering_it.iter().map(move |b| (a, b)));
        // A tour comes from another city than it goes on to.
        let pairs = pairs.filter(|(a, b)| a.1[1] as usize != entering + b.1[0] as usize);
        let dearer = pairs.map(|(a, b)| if a.0 >= b.0 { *a } else { *b });
        let cheapest = dearer.min_by(|a, b| a.0.total_cmp(&b.0));
        cheapest.expect("there are at least 3 cities")
    }
}

/// The check for coordinates, with a k-d tree.
pub(crate) struct NearCheck<'a, R> {
    pub(crate) costs: &'a Coordinates<R>,
    pub(crate) near: &'a KdTree,
    pub(crate) stop: &'a AtomicBool,
}

impl<R: Rounding> Check for NearCheck<'_, R> {
    type Costs = Coordinates<R>;

    fn costs(&self) -> &Self::Costs {
        self.costs
    }

    fn whole(&self) -> bool {
        R::WHOLE
    }

    fn stop(&self) -> &AtomicBool {
        self.stop
    }

    /// Any two cities were in different parts until one edge joined these, which is also the dearest
    /// edge on the way between the two in the tree. So their own edge would have to be cheaper than
    /// that one. For each pair, this looks from the city in the part that was taken in, which is never
    /// the larger one. That takes at most cities * log2(cities) searches.
    fn missing(&self, tree: &Tree, prices: &[f64]) -> Result<Vec<[u32; 2]>, Error> {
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

    /// Looks at the same parts as [`missing`](Self::missing), but only for edges to the part that took
    /// this one in, as it was before. So it comes across every pair exactly once.
    fn cheap_edges(
        &self,
        tree: &Tree,
        prices: &[f64],
        limit: &dyn Fn(f64) -> f64,
        most: usize,
    ) -> Result<Option<Vec<[u32; 2]>>, Error> {
        let list = PartList::new(tree);
        let near = PricedKdTree::new(self.near, prices, &list.places);
        let mut found = Vec::new();
        for &first in &list.cities {
            let up = tree.up[first as usize];
            if up == first {
                continue;
            }
            let part = list.stretch(first);
            let other_part = list.places[up as usize]..part.start;
            let limit = limit(tree.link[first as usize]);
            for &city in &list.cities[part.start as usize..part.end as usize] {
                check_stop(self.stop)?;
                near.edges_up_to::<R>(city as usize, other_part.clone(), limit, most, &mut found);
                if found.len() > most {
                    return Ok(None);
                }
            }
        }
        Ok(Some(found))
    }

    fn prove(
        &self,
        endpoints: EndpointMode,
        time_is_up: &mut dyn FnMut() -> bool,
    ) -> Result<Proof, Error> {
        let cities = self.costs.cities();
        let mut graph = SparseGraph::closed_for(endpoints, cities);
        let pairs = pairs_nearby(self.near, cities, self.stop)?;
        add_all(&mut graph, self.costs, pairs);

        // If the prices turn out bad, this bound can be the better one. It also joins the graph if it
        // consists of several parts.
        let none = vec![0.0; cities];
        let mut bounds = vec![(self.bound(&mut graph, endpoints, &none)?, none)];
        // Between clusters far apart, the graph has few edges. The rounds then push up the prices
        // against those that it lacks, until the last check takes that away again. It also adds these
        // edges, so starting again helps.
        for checks in [CHECKS, MORE_CHECKS] {
            let rounds = PriceRounds::new(&mut graph);
            let step = rounds.mean_edge;
            let (on_graph, with_prices) = improved(
                self, &mut graph, endpoints, rounds, step, checks, time_is_up,
            )?;
            let bound = with_prices.0;
            bounds.push(with_prices);
            if bound >= (1.0 - LARGEST_LOSS) * on_graph {
                break;
            }
        }
        Ok(Proof::highest(bounds, graph))
    }
}
