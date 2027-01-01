//! What is different about the [lower bound](crate::Instance::lower_bound) if the costs come from a
//! matrix: there are no places, so every search for cheap edges goes through it row by row.

use std::sync::atomic::AtomicBool;

use crate::assignment::assignment;
use crate::cheapest_arcs::CheapestArcs;
use crate::city_prices::{PriceRounds, SparseGraph, Tree, center};
use crate::costs::{Costs, Matrix};
use crate::error::{Error, check_stop};
use crate::instance::EndpointMode;
use crate::lower_bound::{CHECKS, Check, PartList, Proof, add_all, improved};

/// How many of the cheapest edges of each city the sparse graph starts with, or how many out of and
/// into each city.
const CHEAPEST: usize = 8;
/// How many of its edges to other parts each city adds to that.
const TO_OTHER_PARTS: usize = 5;
/// How many edges the check names per city at most. More would hardly save further checks.
const MISSING_PER_CITY: usize = 5;
/// The largest relative rounding error at which one price per city still counts as making a matrix
/// symmetric.
const SYMMETRY_TOLERANCE: f64 = 1e-12;
/// The largest difference that may remain, compared with the costs of the pair itself. Otherwise a
/// single missing connection at 1e9 would hide that other pairs are far from symmetric.
const TOLERANCE_WITHIN_PAIR: f64 = 1e-6;

pub(crate) fn for_matrix<const SYMMETRIC: bool>(
    costs: &Matrix<SYMMETRIC>,
    endpoints: EndpointMode,
    stop: &AtomicBool,
) -> Result<f64, Error> {
    let cities = costs.cities;
    match (cities, endpoints) {
        (1, _) => return Ok(0.0),
        (2, EndpointMode::RoundTrip) => return Ok(costs.cost(0, 1) + costs.cost(1, 0)),
        _ => {}
    }
    let check = RowCheck {
        costs,
        whole: has_whole_costs(costs, endpoints),
        stop,
    };
    Ok(prove(&check, endpoints, &mut || false)?.bound)
}

/// [`Check::prove`] for matrices.
fn prove<const SYMMETRIC: bool>(
    check: &RowCheck<SYMMETRIC>,
    endpoints: EndpointMode,
    time_is_up: &mut dyn FnMut() -> bool,
) -> Result<Proof, Error> {
    let RowCheck { costs, stop, .. } = *check;
    let cities = costs.cities;
    let mut graph = SparseGraph::closed_for(endpoints, cities);
    let mut of_assignment = 0.0;
    let equalizing = if SYMMETRIC {
        Some(vec![0.0; cities])
    } else {
        graph = graph.with_directions();
        equalizing_prices(costs, stop)?
    };
    // One direction of an edge is then as good as the other. If the graph had only one, the price
    // rounds would push up the prices against it, and the check would take that away again.
    let both_ways = !SYMMETRIC && equalizing.is_some();
    let add = |graph: &mut SparseGraph, mut pairs: Vec<[u32; 2]>| {
        if both_ways {
            pairs.extend_from_within(..);
            let half = pairs.len() / 2;
            pairs[half..].iter_mut().for_each(|pair| pair.reverse());
        }
        graph.remove_known(&mut pairs);
        add_all(graph, costs, pairs);
    };
    let mut prices = match equalizing {
        Some(prices) => without_shares(costs, prices, stop)?,
        None => {
            let assignment = assignment(costs, 1, stop)?;
            if endpoints == EndpointMode::RoundTrip {
                of_assignment = assignment.bound(check.whole);
            }
            assignment.prices
        }
    };
    if !SYMMETRIC {
        center(&mut prices);
    }
    let entering = &prices[prices.len() - cities..];
    let cheapest = CheapestArcs::new(costs, &prices[..cities], entering, CHEAPEST, 1, stop)?;
    add(&mut graph, cheapest.arcs().map(|(_, arc)| arc).collect());

    // If the prices turn out bad, one of these bounds can be the better one. The second is at least
    // what the first prices alone prove, also for paths. They also join the graph if it consists of
    // several parts.
    let none = vec![0.0; prices.len()];
    let without_prices = (check.bound(&mut graph, endpoints, &none)?, none);
    let at_first = check.bound(&mut graph, endpoints, &prices)?;
    let at_first = (at_first, prices.clone());
    let tree = graph.cheapest_tree(&prices);
    let pairs = check.edges_to_other_parts(&tree, &prices)?;
    add(&mut graph, pairs);
    let mut rounds = PriceRounds::starting_from(&mut graph, prices);
    if SYMMETRIC {
        rounds.limit_degrees();
    }
    let step = graph.first_step(&rounds.prices, rounds.mean_edge);
    let (_, with_prices) = improved(
        check, &mut graph, endpoints, rounds, step, CHECKS, time_is_up,
    )?;
    let mut proof = Proof::highest([without_prices, at_first, with_prices], graph);
    proof.bound = proof.bound.max(of_assignment);
    Ok(proof)
}

/// Whether all costs that a tour or path with these ends can contain are whole numbers.
pub(crate) fn has_whole_costs<const SYMMETRIC: bool>(
    costs: &Matrix<SYMMETRIC>,
    endpoints: EndpointMode,
) -> bool {
    let never_paid = |from: usize, to: usize| match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => false,
        EndpointMode::FixedStart { start } => !SYMMETRIC && to == start,
        EndpointMode::FixedStartAndEnd { start, end } => {
            let joins_ends = [from, to] == [start, end] || [from, to] == [end, start];
            !SYMMETRIC && (to == start || from == end) || costs.cities > 2 && joins_ends
        }
    };
    let mut rows = costs.costs.chunks_exact(costs.cities).enumerate();
    rows.all(|(from, row)| {
        let mut row = row.iter().enumerate();
        row.all(|(to, cost)| cost.fract() == 0.0 || from == to || never_paid(from, to))
    })
}

/// If one price per city makes the matrix symmetric, the prices for leaving and entering that do so.
/// Costs like "distance plus a service time at each city" are of this kind.
pub(crate) fn equalizing_prices<const SYMMETRIC: bool>(
    costs: &Matrix<SYMMETRIC>,
    stop: &AtomicBool,
) -> Result<Option<Vec<f64>>, Error> {
    /// The matrix is read in tiles of this size, because reading whole columns is slow.
    const TILE: usize = 64;
    let cities = costs.cities;
    // How much dearer each city is to leave than to enter, compared with city 0.
    let with_first = |city: usize| [(city, 0), (0, city)].map(|(from, to)| costs.cost(from, to));
    let mut dearer = vec![0.0; cities];
    // The size of the numbers that this comes from, which says how large rounding errors are.
    let mut sizes = vec![0.0; cities];
    for city in 1..cities {
        let [there, back] = with_first(city);
        (dearer[city], sizes[city]) = (there - back, there.max(back));
    }
    for rows in (0..cities).step_by(TILE) {
        check_stop(stop)?;
        for columns in (rows..cities).step_by(TILE) {
            for a in rows..cities.min(rows + TILE) {
                for b in columns.max(a + 1)..cities.min(columns + TILE) {
                    let (there, back) = (costs.cost(a, b), costs.cost(b, a));
                    let left = (there - back) - (dearer[a] - dearer[b]);
                    let within_pair = TOLERANCE_WITHIN_PAIR * there.max(back);
                    let size = there.max(back).max(sizes[a]).max(sizes[b]);
                    if left.abs() > within_pair.min(SYMMETRY_TOLERANCE * size) {
                        return Ok(None);
                    }
                }
            }
        }
    }
    let leaving = dearer.iter().map(|dearer| -dearer / 2.0);
    let entering = dearer.iter().map(|dearer| dearer / 2.0);
    Ok(Some(leaving.chain(entering).collect()))
}

/// Takes what every tour has to pay at each city out of the costs, for a matrix that is symmetric with
/// `prices`. The price rounds would take very long to find that if it is much more than the rest, like
/// long service times.
///
/// This lowers all edges into a city by the cheapest one, and then all edges out of a city. Because
/// the matrix is symmetric, doing it the other way around is as good, and so is the mean of both. That
/// keeps it symmetric.
fn without_shares<const SYMMETRIC: bool>(
    costs: &Matrix<SYMMETRIC>,
    mut prices: Vec<f64>,
    stop: &AtomicBool,
) -> Result<Vec<f64>, Error> {
    let cities = costs.cities;
    let mut into = vec![f64::INFINITY; cities];
    let mut out_of = vec![f64::INFINITY; cities];
    {
        let (leaving, entering) = (&prices[..cities], &prices[prices.len() - cities..]);
        let rows = || costs.costs.chunks_exact(cities).enumerate();
        for (from, row) in rows() {
            check_stop(stop)?;
            for (to, (cost, cheapest)) in row.iter().zip(&mut into).enumerate() {
                if to != from {
                    *cheapest = cheapest.min(cost + (leaving[from] + entering[to]));
                }
            }
        }
        for (from, row) in rows() {
            check_stop(stop)?;
            for (to, (cost, cheapest)) in row.iter().zip(&into).enumerate() {
                if to != from {
                    let left = cost + (leaving[from] + entering[to]) - cheapest;
                    out_of[from] = out_of[from].min(left);
                }
            }
        }
    }
    for prices in prices.chunks_exact_mut(cities) {
        for (price, (into, out_of)) in prices.iter_mut().zip(into.iter().zip(&out_of)) {
            *price -= (into + out_of) / 2.0;
        }
    }
    Ok(prices)
}

/// The check of all pairs for matrices, one row after the other.
pub(crate) struct RowCheck<'a, const SYMMETRIC: bool> {
    pub(crate) costs: &'a Matrix<SYMMETRIC>,
    /// Whether all costs are whole numbers.
    pub(crate) whole: bool,
    pub(crate) stop: &'a AtomicBool,
}

impl<const SYMMETRIC: bool> RowCheck<'_, SYMMETRIC> {
    /// Whether to look at the cities after a place in the list, and at those before it. If both
    /// directions cost the same, each pair needs to be looked at only once.
    const SIDES: &'static [bool] = if SYMMETRIC { &[true] } else { &[true, false] };

    /// What the edges out of a city cost with prices, by the city they lead to.
    fn row<'a>(&'a self, city: u32, prices: &'a [f64]) -> impl Fn(u32) -> f64 + 'a {
        let cities = self.costs.cities;
        let row = &self.costs.costs[city as usize * cities..][..cities];
        let leaving = prices[city as usize];
        let entering = &prices[prices.len() - cities..];
        move |other| row[other as usize] + (leaving + entering[other as usize])
    }

    /// More edges for the sparse graph. The cheapest ones of each city can all stay within a cluster,
    /// and then the price rounds would know nothing about the ways between clusters.
    ///
    /// Seen from a city, the tree took in the others in groups, each by a dearer edge than the one
    /// before. This takes the cheapest edge to each group, and keeps those that come closest to
    /// replacing the edge that joined it, relative to what that one costs.
    fn edges_to_other_parts(&self, tree: &Tree, prices: &[f64]) -> Result<Vec<[u32; 2]>, Error> {
        let list = JoinedList::new(tree);
        let joined = list.joined_by.iter().filter(|cost| cost.is_finite());
        let mean = joined.map(|cost| cost.abs()).sum::<f64>() / list.cities.len() as f64;
        // Avoids dividing by 0.
        let unit = 1e-6 * mean + f64::MIN_POSITIVE;
        let mut edges = Vec::new();
        let mut groups = Vec::new();
        for (place, &city) in list.cities.iter().enumerate() {
            check_stop(self.stop)?;
            let priced = self.row(city, prices);
            groups.clear();
            for after in [true, false] {
                // The current group: the edge that joined it, the cheapest edge to it, and where that
                // one leads.
                let mut group = (f64::NEG_INFINITY, f64::INFINITY, city);
                let mut add = |(joined_by, cheapest, other): (f64, f64, u32)| {
                    if other != city {
                        groups.push(((cheapest - joined_by) / (joined_by.abs() + unit), other));
                    }
                };
                for (other, dearest) in list.others(place, after) {
                    if dearest > group.0 {
                        add(group);
                        group = (dearest, f64::INFINITY, city);
                    }
                    let cost = priced(other);
                    if cost < group.1 {
                        (group.1, group.2) = (cost, other);
                    }
                }
                add(group);
            }
            keep_lowest(&mut groups, TO_OTHER_PARTS);
            edges.extend(groups.iter().map(|&(_, other)| [city, other]));
        }
        Ok(edges)
    }
}

impl<const SYMMETRIC: bool> Check for RowCheck<'_, SYMMETRIC> {
    type Costs = Matrix<SYMMETRIC>;

    fn costs(&self) -> &Self::Costs {
        self.costs
    }

    fn whole(&self) -> bool {
        self.whole
    }

    fn stop(&self) -> &AtomicBool {
        self.stop
    }

    /// Compares every edge with the dearest one between its ends in the tree.
    fn missing(&self, tree: &Tree, prices: &[f64]) -> Result<Vec<[u32; 2]>, Error> {
        let list = JoinedList::new(tree);
        let mut missing = Vec::new();
        let mut of_city = Vec::new();
        for (place, &city) in list.cities.iter().enumerate() {
            check_stop(self.stop)?;
            let priced = self.row(city, prices);
            of_city.clear();
            for &after in Self::SIDES {
                for (other, dearest) in list.others(place, after) {
                    let cost = priced(other);
                    if cost < dearest {
                        // Between parts of the graph that no edge joins, the cheapest ones count.
                        let saved = if dearest.is_finite() { dearest } else { 0.0 };
                        of_city.push((cost - saved, other));
                    }
                }
            }
            keep_lowest(&mut of_city, MISSING_PER_CITY);
            missing.extend(of_city.iter().map(|&(_, other)| [city, other]));
        }
        Ok(missing)
    }

    fn cheap_edges(
        &self,
        tree: &Tree,
        prices: &[f64],
        limit: &dyn Fn(f64) -> f64,
        most: usize,
    ) -> Result<Option<Vec<[u32; 2]>>, Error> {
        let list = JoinedList::new(tree);
        let mut found = Vec::new();
        for (place, &city) in list.cities.iter().enumerate() {
            check_stop(self.stop)?;
            let priced = self.row(city, prices);
            for &after in Self::SIDES {
                let others = list.others(place, after);
                let cheap = others.filter(|&(other, dearest)| priced(other) <= limit(dearest));
                found.extend(cheap.map(|(other, _)| [city, other]));
            }
            if found.len() > most {
                return Ok(None);
            }
        }
        Ok(Some(found))
    }

    fn prove(
        &self,
        endpoints: EndpointMode,
        time_is_up: &mut dyn FnMut() -> bool,
    ) -> Result<Proof, Error> {
        prove(self, endpoints, time_is_up)
    }
}

/// Keeps the `count` lowest ones.
fn keep_lowest(found: &mut Vec<(f64, u32)>, count: usize) {
    if found.len() > count {
        found.select_nth_unstable_by(count, |a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        found.truncate(count);
    }
}

/// A [`PartList`] that also tells the dearest edge between any two cities in the tree.
///
/// Each part stands right after cities of the part that took it in, and after all that one had taken
/// in before. So the dearest edge on the way between two cities is the dearest one that joined any of
/// the cities after the first of the two, up to the second.
struct JoinedList {
    cities: Vec<u32>,
    /// For each place in the list, the edge that joined this city, with what it had taken in, to the
    /// part before it. Infinite where the graph is not connected.
    joined_by: Vec<f64>,
}

impl JoinedList {
    fn new(tree: &Tree) -> Self {
        let cities = PartList::new(tree).cities;
        let joined_by = cities
            .iter()
            .map(|&city| tree.link[city as usize])
            .collect();
        Self { cities, joined_by }
    }

    /// The cities after or before a place, beginning next to it, each with the dearest edge on the
    /// way there. That one never falls.
    fn others(&self, place: usize, after: bool) -> impl Iterator<Item = (u32, f64)> {
        let count = if after {
            self.cities.len() - 1 - place
        } else {
            place
        };
        (1..=count).scan(f64::NEG_INFINITY, move |dearest, distance| {
            let (other, joined) = if after {
                (place + distance, place + distance)
            } else {
                (place - distance, place - distance + 1)
            };
            *dearest = dearest.max(self.joined_by[joined]);
            Some((self.cities[other], *dearest))
        })
    }
}
