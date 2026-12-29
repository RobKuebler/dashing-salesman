//! The long edges of the tour. Few edges are long, and they make up the route between clusters.

use crate::candidates::Candidates;
use crate::costs::Costs;
use crate::random::Random;
use crate::search::EDGES_WITH_REVERSALS;
use crate::tour::Exchange;

/// An edge is long if it costs over this many mean edges more than the cheapest candidate of
/// either of its cities.
const MEAN_EDGES: f64 = 5.0;
/// A route kick changes a long edge and some of this many long edges closest to it.
const CLOSEST: usize = 8;

/// The long edges of a tour, kept up to date while the tour changes. Without reversals, these are arcs.
pub(crate) struct LongEdges<'a, C> {
    costs: &'a C,
    candidates: &'a Candidates,
    /// [`MEAN_EDGES`] mean edges of the tour that the list began with.
    ///
    /// This stays the same while the tour gets cheaper. Otherwise every change of the tour could
    /// make edges long in places that it did not touch, and finding them takes a full scan. The
    /// list begins after the first local search, and from there the mean edge falls by only a few
    /// percent.
    limit: f64,
    /// The two cities of each edge, in any order if the costs are symmetric.
    edges: Vec<[u32; 2]>,
    /// What `edges` was at the last [`keep`](Self::keep).
    kept: Vec<[u32; 2]>,
    /// Whether the two may differ. Mostly they do not, and then nothing needs copying.
    changed: bool,
}

impl<'a, C: Costs> LongEdges<'a, C> {
    /// `order` is a tour, with the dummy city if there is one. If it is only a piece of the tour,
    /// `mean_edge` is the one of the whole tour.
    pub(crate) fn new(
        costs: &'a C,
        candidates: &'a Candidates,
        order: &[u32],
        mean_edge: Option<f64>,
    ) -> Self {
        let edges = || {
            let next = order.iter().cycle().skip(1);
            let edges = order.iter().zip(next).map(|(&a, &b)| [a, b]);
            edges.filter(|&[a, b]| !costs.is_locked(a as usize, b as usize))
        };
        let mut long_edges = Self {
            costs,
            candidates,
            limit: 0.0,
            edges: Vec::new(),
            kept: Vec::new(),
            changed: true,
        };
        long_edges.limit = match mean_edge {
            Some(mean_edge) => MEAN_EDGES * mean_edge,
            None => {
                let cost: f64 = edges().map(|[a, b]| long_edges.distance(a, b)).sum();
                MEAN_EDGES * cost / order.len() as f64
            }
        };
        long_edges.edges = edges().filter(|&edge| long_edges.is_long(edge)).collect();
        long_edges.keep();
        long_edges
    }

    /// Follows a move. `ends` are the cities at the [ends](crate::tour::Tour::ends) of the
    /// removed edges.
    pub(crate) fn apply(&mut self, exchange: &Exchange, ends: &[u32]) {
        for (end, &other) in exchange.joined().iter().enumerate() {
            let other = usize::from(other);
            // Every edge has two ends, but counts once.
            if end % 2 == 0 {
                self.remove([ends[end], ends[end + 1]]);
            }
            // Arcs leave the even ends.
            let (from, to) = if end % 2 == 0 {
                (end, other)
            } else {
                (other, end)
            };
            let edge = [ends[from], ends[to]];
            if end < other && self.is_long(edge) {
                self.edges.push(edge);
                self.changed = true;
            }
        }
    }

    fn remove(&mut self, [a, b]: [u32; 2]) {
        if !self.is_long([a, b]) {
            return;
        }
        // A move can take out the arc from `a` to `b` and add the one back.
        let same = |&edge: &[u32; 2]| edge == [a, b] || C::SYMMETRIC && edge == [b, a];
        if let Some(index) = self.edges.iter().position(same) {
            self.edges.swap_remove(index);
            self.changed = true;
        }
    }

    /// Makes all changes so far final.
    pub(crate) fn keep(&mut self) {
        if self.changed {
            self.kept.clone_from(&self.edges);
            self.changed = false;
        }
    }

    /// Takes back all changes since the last [`keep`](Self::keep).
    pub(crate) fn undo(&mut self) {
        if self.changed {
            self.edges.clone_from(&self.kept);
            self.changed = false;
        }
    }

    pub(crate) fn count(&self) -> usize {
        self.edges.len()
    }

    #[cfg(test)]
    pub(crate) fn list(&self) -> &[[u32; 2]] {
        &self.edges
    }

    /// Chooses 2 to 4 long edges that lie close together. Returns none if there is at most one.
    pub(crate) fn choose(&self, random: &mut Random) -> Vec<[u32; 2]> {
        if self.edges.len() < 2 {
            return Vec::new();
        }
        let first = random.below(self.edges.len());
        let mut chosen = vec![self.edges[first]];
        let mut others: Vec<_> = (self.edges.iter().enumerate())
            .filter(|&(other, _)| other != first)
            .map(|(_, &edge)| (self.between(chosen[0], edge), edge))
            .collect();
        if others.len() > CLOSEST {
            others.select_nth_unstable_by(CLOSEST, |a, b| a.0.total_cmp(&b.0));
            others.truncate(CLOSEST);
        }
        for _ in 0..(1 + random.below(EDGES_WITH_REVERSALS - 1)).min(others.len()) {
            chosen.push(others.swap_remove(random.below(others.len())).1);
        }
        chosen
    }

    /// The distance between the closest ends of two edges.
    fn between(&self, one: [u32; 2], other: [u32; 2]) -> f64 {
        one.into_iter()
            .flat_map(|a| {
                other.map(|b| {
                    if a == b {
                        0.0
                    } else if C::SYMMETRIC {
                        self.distance(a, b)
                    } else {
                        self.distance(a, b).min(self.distance(b, a))
                    }
                })
            })
            .fold(f64::INFINITY, f64::min)
    }

    /// Nobody asks for the locked edge, because no move takes it out. An edge at the dummy city is
    /// never long, because its distance is 0.
    fn is_long(&self, [a, b]: [u32; 2]) -> bool {
        let distance = self.distance(a, b);
        let into = || {
            if C::SYMMETRIC {
                self.cheapest_candidate(b)
            } else {
                self.cheapest_way_into(b)
            }
        };
        // Almost all edges fail the first check, which is why the others may take longer.
        distance > self.limit
            && distance - self.cheapest_candidate(a) > self.limit
            && distance - into() > self.limit
    }

    /// What the cheapest candidate arc into `city` costs. Without reversals, a dummy city counts like any other,
    /// because these costs do not know it.
    fn cheapest_way_into(&self, city: u32) -> f64 {
        let candidates = self.candidates.into(city).iter();
        let distances = candidates.map(|&(_, from)| self.distance(from, city));
        distances.fold(f64::INFINITY, f64::min)
    }

    /// What the way to the cheapest candidate of `city` costs, not counting the dummy city.
    fn cheapest_candidate(&self, city: u32) -> f64 {
        let candidates = self.candidates.of(city).iter().map(|&(_, other)| other);
        let real = candidates.filter(|&other| Some(other as usize) != self.costs.dummy_city());
        let distances = real.map(|other| self.distance(city, other));
        distances.fold(f64::INFINITY, f64::min)
    }

    /// Long edges are measured in mean edges, so prices do not count.
    fn distance(&self, a: u32, b: u32) -> f64 {
        self.costs.cost_without_prices(a as usize, b as usize)
    }
}
