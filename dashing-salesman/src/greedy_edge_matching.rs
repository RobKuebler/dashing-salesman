use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::sync::atomic::AtomicBool;
use std::vec;

use crate::costs::{Costs, with_costs};
use crate::error::{Error, check_stop};
use crate::instance::{EndpointMode, Instance};
use crate::kd_tree::KdTree;
use crate::trip::Trip;

/// How many of its cheapest edges a city looks up at first. The number doubles every time they run
/// out, so that cities competing for the same few others do not have to look again and again.
///
/// It must be above 2: that many cities can have a free side although no edge to them fits.
const FIRST_LOOKUP: usize = 8;

impl Instance {
    /// Builds a tour or path by always taking the cheapest edge that still fits, until all cities
    /// are joined. If several edges cost the same, it may take any of them first.
    ///
    /// Returns the trip. Setting `stop` from another thread ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Stopped`] if `stop` was set.
    pub fn greedy_edge_matching(&self, stop: &AtomicBool) -> Result<Trip, Error> {
        let order =
            with_costs!(&self.costs, costs => greedy_edge_matching(costs, self.endpoints, stop))?;
        Ok(self.trip(order))
    }
}

/// An edge that does not fit never fits again later, because the pieces only grow. So it is enough
/// to queue the cheapest edge of each city. If it no longer fits when its turn comes, the city's
/// next one replaces it.
///
/// Leaves out dummy cities, if the costs have any.
pub(crate) fn greedy_edge_matching<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    greedy_edge_matching_after(costs, endpoints, &[], stop)
}

/// Like [`greedy_edge_matching`], but first tries the edges in `first`, in their order.
pub(crate) fn greedy_edge_matching_after<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    first: &[[u32; 2]],
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let cities = costs.real_cities();
    if cities == 1 {
        return Ok(vec![0]);
    }
    let mut pieces = Pieces::new(cities, C::SYMMETRIC, endpoints);
    let mut lookups = Lookups {
        costs,
        tree: costs.coordinates().map(KdTree::new),
        found: vec![Vec::new().into_iter(); cities],
        size: vec![FIRST_LOOKUP; cities],
    };
    // The exception is the edge that joins the pieces of two fixed ends: it only fits as the last
    // one, and then it is the only one left.
    let last_by_itself = matches!(endpoints, EndpointMode::FixedStartAndEnd { .. });
    let mut missing = cities - 1 - usize::from(last_by_itself);
    for edge in first {
        check_stop(stop)?;
        let [from, to] = edge.map(|city| city as usize);
        if missing > 0 && pieces.fits(from, to) {
            pieces.join(from, to);
            missing -= 1;
            lookups.remove_if_full(&pieces, [from, to]);
        }
    }

    // The bits of numbers from 0 on sort like the numbers. With prices, costs can also be below 0,
    // and those sort the right way with all other bits flipped. Adding 0 turns -0 into 0.
    let sortable = |cost: f64| {
        let bits = (cost + 0.0).to_bits() as i64;
        bits ^ ((bits >> 63) & i64::MAX)
    };
    // Among equal costs, a city keeps its turn until it is done. Otherwise, many cities in one
    // place would all look for a new edge after every single one taken.
    let entry = |from, to| Reverse((sortable(costs.cost(from, to)), from, to));
    let mut queue = BinaryHeap::with_capacity(cities);
    for from in 0..cities {
        check_stop(stop)?;
        queue.extend(lookups.next(&pieces, from).map(|to| entry(from, to)));
    }

    while missing > 0 {
        check_stop(stop)?;
        let Reverse((_, from, to)) = queue.pop().expect("some edge always fits");
        if pieces.fits(from, to) {
            pieces.join(from, to);
            missing -= 1;
            lookups.remove_if_full(&pieces, [from, to]);
        }
        queue.extend(lookups.next(&pieces, from).map(|to| entry(from, to)));
    }
    if let EndpointMode::FixedStartAndEnd { start, end } = endpoints {
        pieces.join(pieces.other_end[start], pieces.other_end[end]);
    }
    Ok(pieces.order(endpoints))
}

/// The edges each city looked up but has not tried yet.
struct Lookups<'a, C> {
    costs: &'a C,
    /// Holds the cities with a free side. Only for coordinates.
    tree: Option<KdTree>,
    /// Where the edges of each city lead, cheapest first.
    found: Vec<vec::IntoIter<usize>>,
    /// How many edges each city looks up next time.
    size: Vec<usize>,
}

impl<C: Costs> Lookups<'_, C> {
    /// No later lookup finds those of the cities that have no free side any more.
    fn remove_if_full(&mut self, pieces: &Pieces, cities: [usize; 2]) {
        if let Some(tree) = &mut self.tree {
            for city in cities {
                if pieces.free_side(city, ENTER).is_none() {
                    tree.remove(city);
                }
            }
        }
    }

    /// Where the cheapest edge from `from` leads that fits and was not returned before.
    fn next(&mut self, pieces: &Pieces, from: usize) -> Option<usize> {
        pieces.free_side(from, LEAVE)?;
        let fits = |&to: &usize| pieces.fits(from, to);
        if let Some(to) = self.found[from].find(fits) {
            return Some(to);
        }
        self.found[from] = self.look_up(pieces, from, self.size[from]).into_iter();
        self.size[from] *= 2;
        self.found[from].find(fits)
    }

    /// The `count` cities with a free side that are cheapest to reach from `from`.
    fn look_up(&self, pieces: &Pieces, from: usize, count: usize) -> Vec<usize> {
        if let Some(tree) = &self.tree {
            return tree.nearest(from, count, None);
        }
        let mut edges: Vec<_> = (0..self.costs.real_cities())
            .filter(|&to| to != from && pieces.free_side(to, ENTER).is_some())
            .map(|to| (self.costs.cost(from, to), to))
            .collect();
        let by_cost = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0);
        if edges.len() > count {
            edges.select_nth_unstable_by(count, by_cost);
            edges.truncate(count);
        }
        edges.sort_unstable_by(by_cost);
        let mut found: Vec<_> = edges.into_iter().map(|(_, to)| to).collect();
        // It took over the memory of all edges. Kept for every city, that is more than the matrix.
        found.shrink_to_fit();
        found
    }
}

/// The two sides of a city. Without directions, an edge may use either.
const ENTER: usize = 0;
const LEAVE: usize = 1;

/// What a side holds instead of a city: no edge yet, or none allowed because of a fixed end.
const FREE: usize = usize::MAX;
const CLOSED: usize = usize::MAX - 1;

/// The paths that the edges taken so far form. In the beginning, each city is one of its own.
struct Pieces {
    symmetric: bool,
    /// The city joined to each side of a city.
    joined: Vec<[usize; 2]>,
    /// The other end of the piece, for cities at an end. A single city is both ends.
    other_end: Vec<usize>,
    fixed_ends: Option<[usize; 2]>,
}

impl Pieces {
    fn new(cities: usize, symmetric: bool, endpoints: EndpointMode) -> Self {
        let mut joined = vec![[FREE; 2]; cities];
        let mut fixed_ends = None;
        match endpoints {
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => {}
            EndpointMode::FixedStart { start } => joined[start][ENTER] = CLOSED,
            EndpointMode::FixedStartAndEnd { start, end } => {
                joined[start][ENTER] = CLOSED;
                joined[end][LEAVE] = CLOSED;
                fixed_ends = Some([start, end]);
            }
        }
        Self {
            symmetric,
            joined,
            other_end: (0..cities).collect(),
            fixed_ends,
        }
    }

    /// The side of `city` that can take an edge which enters or leaves it.
    fn free_side(&self, city: usize, side: usize) -> Option<usize> {
        if self.joined[city][side] == FREE {
            Some(side)
        } else if self.symmetric && self.joined[city][1 - side] == FREE {
            Some(1 - side)
        } else {
            None
        }
    }

    fn fits(&self, from: usize, to: usize) -> bool {
        let ends = [self.other_end[from], self.other_end[to]];
        self.free_side(from, LEAVE).is_some()
            && self.free_side(to, ENTER).is_some()
            && ends[0] != to
            && self
                .fixed_ends
                .is_none_or(|[start, end]| ends != [start, end] && ends != [end, start])
    }

    fn join(&mut self, from: usize, to: usize) {
        for (city, side, other) in [(from, LEAVE, to), (to, ENTER, from)] {
            let side = self.free_side(city, side).expect("the edge fits");
            self.joined[city][side] = other;
        }
        let ends = [self.other_end[from], self.other_end[to]];
        self.other_end[ends[0]] = ends[1];
        self.other_end[ends[1]] = ends[0];
    }

    /// The cities in the order of the only piece left.
    fn order(&self, endpoints: EndpointMode) -> Vec<usize> {
        let mut city = match endpoints {
            EndpointMode::FixedStart { start } | EndpointMode::FixedStartAndEnd { start, .. } => {
                start
            }
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => (0..self.joined.len())
                .find(|&city| self.free_side(city, ENTER).is_some())
                .expect("the piece has two ends"),
        };
        let mut before = FREE;
        let mut order = vec![city];
        while order.len() < self.joined.len() {
            let next = self.joined[city]
                .into_iter()
                .find(|&next| next != FREE && next != CLOSED && next != before)
                .expect("the piece holds all cities");
            (before, city) = (city, next);
            order.push(city);
        }
        order
    }
}
