//! Paths as round trips: a locked edge joins the ends of the path, or a dummy city lies between
//! them. The search handles these two and otherwise knows nothing about paths.

use crate::costs::Costs;

/// The costs of the round trip that stands for a path. `LOCKED` and `DUMMY` say what it has, so that
/// each kind is compiled separately:
///
/// | Endpoint mode       | Locked edge    | Dummy city |
/// |---------------------|----------------|------------|
/// | Fixed start and end | end to start   | no         |
/// | Fixed start         | dummy to start | yes        |
/// | Both ends free      | none           | yes        |
///
/// The dummy city comes after all others.
pub(crate) struct Path<'a, C, const LOCKED: bool, const DUMMY: bool> {
    costs: &'a C,
    /// The city after the end of the path, and the start. Without a locked edge, only the first one
    /// means something.
    locked: [usize; 2],
    largest: f64,
}

impl<'a, C: Costs> Path<'a, C, true, false> {
    pub(crate) fn between(costs: &'a C, start: usize, end: usize) -> Self {
        let mut largest = costs.largest();
        // Nobody travels from one end to the other. If that costs far more than anything else, it
        // must not make the search ignore small gains.
        if costs.coordinates().is_none() && costs.cost(start, end) == largest {
            largest = (0..costs.cities())
                .flat_map(|a| (0..a).map(move |b| (a, b)))
                .filter(|&edge| edge != (start, end) && edge != (end, start))
                .fold(0.0, |largest, (a, b)| largest.max(costs.cost(a, b)));
        }
        Self {
            costs,
            locked: [end, start],
            largest,
        }
    }
}

impl<'a, C: Costs> Path<'a, C, true, true> {
    pub(crate) fn from(costs: &'a C, start: usize) -> Self {
        Self {
            costs,
            locked: [costs.cities(), start],
            largest: costs.largest(),
        }
    }
}

impl<'a, C: Costs> Path<'a, C, false, true> {
    pub(crate) fn anywhere(costs: &'a C) -> Self {
        Self {
            costs,
            locked: [costs.cities(); 2],
            largest: costs.largest(),
        }
    }
}

/// `with_round_trip!(costs, endpoints, tour_costs, open => body)` compiles `body` for the round trip
/// behind each endpoint mode and runs the right one. `open` turns its order into the one asked for.
macro_rules! with_round_trip {
    ($costs:expr, $endpoints:expr, $tour_costs:ident, $open:ident => $body:expr) => {
        match $endpoints {
            $crate::EndpointMode::RoundTrip => {
                let $tour_costs = $costs;
                let $open = |order: Vec<usize>| order;
                $body
            }
            $crate::EndpointMode::FixedStartAndEnd { start, end } => {
                let $tour_costs = &$crate::path::Path::between($costs, start, end);
                let $open = |order| $tour_costs.open(order);
                $body
            }
            $crate::EndpointMode::FixedStart { start } => {
                let $tour_costs = &$crate::path::Path::from($costs, start);
                let $open = |order| $tour_costs.open(order);
                $body
            }
            $crate::EndpointMode::FreeEnds => {
                let $tour_costs = &$crate::path::Path::anywhere($costs);
                let $open = |order| $tour_costs.open(order);
                $body
            }
        }
    };
}
pub(crate) use with_round_trip;

impl<C, const LOCKED: bool, const DUMMY: bool> Path<'_, C, LOCKED, DUMMY> {
    /// Turns a round trip into the path that it stands for.
    pub(crate) fn open(&self, mut order: Vec<usize>) -> Vec<usize> {
        let [last, start] = self.locked;
        let place = order.iter().position(|&city| city == last);
        order.rotate_left(place.expect("an order visits every city") + 1);
        let before_last = order.len() - 1;
        if LOCKED && order[0] != start {
            order[..before_last].reverse();
        }
        if DUMMY {
            order.pop();
        }
        order
    }
}

impl<C: Costs, const LOCKED: bool, const DUMMY: bool> Costs for Path<'_, C, LOCKED, DUMMY> {
    type Rounding = C::Rounding;

    const SYMMETRIC: bool = C::SYMMETRIC;

    fn cities(&self) -> usize {
        self.costs.cities() + usize::from(DUMMY)
    }

    /// The locked edge costs what it costs in the instance. Checking for it here would slow the
    /// search down, so everything that adds up or compares edges leaves it out instead.
    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        if DUMMY && from.max(to) == self.costs.cities() {
            return 0.0;
        }
        self.costs.cost(from, to)
    }

    fn largest(&self) -> f64 {
        self.largest
    }

    fn coordinates(&self) -> Option<&[[f64; 2]]> {
        self.costs.coordinates()
    }

    #[inline]
    fn locked_edge(&self) -> Option<[usize; 2]> {
        LOCKED.then_some(self.locked)
    }

    #[inline]
    fn dummy_city(&self) -> Option<usize> {
        DUMMY.then(|| self.costs.cities())
    }
}
