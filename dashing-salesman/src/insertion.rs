//! Cheapest and k-regret insertion. Both grow a tour or path by putting one city after another
//! between two neighbours.

use std::sync::atomic::AtomicBool;

use crate::costs::{Costs, with_costs};
use crate::error::{Error, check_stop};
use crate::initial_city::InitialCity;
use crate::instance::{EndpointMode, Instance};
use crate::trip::Trip;

impl Instance {
    /// Builds a tour or path by repeatedly inserting the city that makes it grow least, at the
    /// position where it does so.
    ///
    /// `initial_city` is where building begins. Returns the trip. Setting `stop` from another
    /// thread ends the call.
    ///
    /// # Errors
    ///
    /// The same as [`nearest_city`](Self::nearest_city).
    pub fn cheapest_insertion(
        &self,
        initial_city: InitialCity,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        with_costs!(&self.costs, costs => self.over_initial_cities(
            initial_city,
            stop,
            |first| cheapest_insertion(Partial::new(costs, self.endpoints, first), stop),
        ))
    }

    /// Builds a tour or path by repeatedly inserting the city with the largest regret for `k`, at
    /// its cheapest position. Equal regrets go to the city that is cheapest to insert, then to
    /// the lowest number. While there are fewer than `k` positions, it takes the cheapest
    /// insertion.
    ///
    /// `k` is at least 2, and `initial_city` is where building begins. Returns the trip. Setting
    /// `stop` from another thread ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if `k` is below 2, and otherwise the same as
    /// [`nearest_city`](Self::nearest_city).
    pub fn regret_insertion(
        &self,
        k: usize,
        initial_city: InitialCity,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        if k < 2 {
            return Err(Error::Invalid(format!("k is {k}, but must be at least 2")));
        }
        // There are never more positions than cities, so a larger k never has enough of them.
        if k > self.cities() {
            return self.cheapest_insertion(initial_city, stop);
        }
        with_costs!(&self.costs, costs => self.over_initial_cities(
            initial_city,
            stop,
            |first| regret_insertion(Partial::new(costs, self.endpoints, first), k, stop),
        ))
    }
}

/// A tour or path that does not hold every city yet.
///
/// The number after the last city stands for an open end: it costs nothing to travel to or from.
/// An edge is named after the city it leaves.
struct Partial<'a, C> {
    costs: &'a C,
    next: Vec<usize>,
    head: usize,
    tail: usize,
    outside: Vec<usize>,
}

impl<'a, C: Costs> Partial<'a, C> {
    fn new(costs: &'a C, endpoints: EndpointMode, first: usize) -> Self {
        let open = costs.cities();
        let (head, tail) = match endpoints {
            EndpointMode::RoundTrip => (first, first),
            EndpointMode::FixedStartAndEnd { end, .. } => (first, end),
            EndpointMode::FixedStart { .. } => (first, open),
            EndpointMode::FreeEnds => (open, open),
        };
        let mut next = vec![open; open + 1];
        next[head] = tail;
        if endpoints == EndpointMode::FreeEnds {
            next[open] = first;
            next[first] = open;
        }
        let outside = (0..open)
            .filter(|&city| city != first && city != tail)
            .collect();
        Self {
            costs,
            next,
            head,
            tail,
            outside,
        }
    }

    fn cost(&self, from: usize, to: usize) -> f64 {
        let open = self.costs.cities();
        if from == to || from == open || to == open {
            0.0
        } else {
            self.costs.cost(from, to)
        }
    }

    /// How much longer the trip gets with `city` between `from` and `to`.
    fn increase(&self, city: usize, from: usize, to: usize) -> f64 {
        self.cost(from, city) + self.cost(city, to) - self.cost(from, to)
    }

    /// The edges in the order in which they are visited.
    fn edges(&self) -> impl Iterator<Item = (usize, usize)> {
        let mut from = Some(self.head);
        std::iter::from_fn(move || {
            let city = from?;
            let to = self.next[city];
            from = (to != self.tail).then_some(to);
            Some((city, to))
        })
    }

    /// Puts `city` into the edge that leaves `from`.
    fn insert(&mut self, city: usize, from: usize) {
        self.next[city] = self.next[from];
        self.next[from] = city;
        self.outside.retain(|&other| other != city);
    }

    fn into_order(self) -> Vec<usize> {
        let open = self.costs.cities();
        let mut order: Vec<usize> = self
            .edges()
            .map(|(from, _)| from)
            .filter(|&city| city != open)
            .collect();
        if self.tail != open && self.tail != self.head {
            order.push(self.tail);
        }
        order
    }
}

/// Every edge remembers its cheapest outside city, so that a step only looks through all of them
/// for the two new edges and for those that lose theirs.
fn cheapest_insertion<C: Costs>(
    mut partial: Partial<'_, C>,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    // The increase and the city, the lowest-numbered one among equals.
    let cheapest = |partial: &Partial<'_, C>, from: usize| {
        let to = partial.next[from];
        let mut best = (f64::INFINITY, usize::MAX);
        for &city in &partial.outside {
            let increase = partial.increase(city, from, to);
            if increase < best.0 {
                best = (increase, city);
            }
        }
        best
    };
    let mut cache = vec![(f64::INFINITY, usize::MAX); partial.next.len()];
    for (from, _) in partial.edges() {
        check_stop(stop)?;
        cache[from] = cheapest(&partial, from);
    }
    while !partial.outside.is_empty() {
        check_stop(stop)?;
        let mut best = ((f64::INFINITY, usize::MAX), usize::MAX);
        for (from, _) in partial.edges() {
            if cache[from] < best.0 {
                best = (cache[from], from);
            }
        }
        let ((_, city), from) = best;
        partial.insert(city, from);
        for (edge, _) in partial.edges() {
            if edge == from || edge == city || cache[edge].1 == city {
                check_stop(stop)?;
                cache[edge] = cheapest(&partial, edge);
            }
        }
    }
    Ok(partial.into_order())
}

/// Every outside city remembers its `k` smallest increases, smallest first, so that a step only
/// looks through all edges for the cities that lose one of them.
fn regret_insertion<C: Costs>(
    mut partial: Partial<'_, C>,
    k: usize,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let add = |smallest: &mut Vec<f64>, increase: f64| {
        let position = smallest.partition_point(|&other| other <= increase);
        if position < k {
            smallest.truncate(k - 1);
            smallest.insert(position, increase);
        }
    };
    let look_through = |partial: &Partial<'_, C>, city: usize, smallest: &mut Vec<f64>| {
        smallest.clear();
        for (from, to) in partial.edges() {
            add(smallest, partial.increase(city, from, to));
        }
    };
    let mut smallest = vec![Vec::new(); partial.costs.cities()];
    for &city in &partial.outside {
        check_stop(stop)?;
        look_through(&partial, city, &mut smallest[city]);
    }
    while !partial.outside.is_empty() {
        check_stop(stop)?;
        // The regret, the cheapest increase and the city.
        let mut best = (f64::NEG_INFINITY, f64::INFINITY, usize::MAX);
        for &city in &partial.outside {
            let increases = &smallest[city];
            let regret = increases.get(k - 1).map_or(0.0, |kth| kth - increases[0]);
            if regret > best.0 || (regret == best.0 && increases[0] < best.1) {
                best = (regret, increases[0], city);
            }
        }
        let (_, increase, city) = best;
        let (from, to) = partial
            .edges()
            .find(|&(from, to)| partial.increase(city, from, to) == increase)
            .expect("an edge has the smallest increase");
        partial.insert(city, from);
        for &other in &partial.outside {
            check_stop(stop)?;
            let increases = &mut smallest[other];
            let lost = partial.increase(other, from, to);
            if increases.len() < k || lost <= increases[k - 1] {
                look_through(&partial, other, increases);
            } else {
                add(increases, partial.increase(other, from, city));
                add(increases, partial.increase(other, city, to));
            }
        }
    }
    Ok(partial.into_order())
}
