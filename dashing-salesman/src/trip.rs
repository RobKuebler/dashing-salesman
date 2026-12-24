use crate::costs::{Costs, with_costs};
use crate::instance::{EndpointMode, Instance};

/// A tour or path through all cities, and what it costs.
#[derive(Clone, Debug, PartialEq)]
pub struct Trip {
    /// The cities as they are visited, without the first city repeated at the end.
    ///
    /// Round trips begin at city 0. On symmetric instances they go to the lower-numbered
    /// neighbour of city 0 first, and paths with both ends free begin at the lower-numbered end.
    pub order: Vec<usize>,
    /// The sum of the costs along `order`, including the way back in a round trip.
    pub cost: f64,
}

impl Instance {
    /// Every method that finds a tour or path ends here: brings `order` into the promised form
    /// and calculates its cost from the original costs.
    pub(crate) fn trip(&self, mut order: Vec<usize>) -> Trip {
        let last = order.len() - 1;
        match self.endpoints {
            EndpointMode::RoundTrip => {
                let zero = order.iter().position(|&city| city == 0);
                order.rotate_left(zero.expect("an order visits every city"));
                if self.symmetric() && last > 0 && order[1] > order[last] {
                    order[1..].reverse();
                }
            }
            EndpointMode::FreeEnds => {
                if self.symmetric() && order[0] > order[last] {
                    order.reverse();
                }
            }
            EndpointMode::FixedStart { .. } | EndpointMode::FixedStartAndEnd { .. } => {}
        }
        let cost = with_costs!(&self.costs, costs => order_cost(costs, self.endpoints, &order));
        Trip { order, cost }
    }
}

/// What `order` costs, with the way back to its first city in a round trip.
pub(crate) fn order_cost<C: Costs>(costs: &C, endpoints: EndpointMode, order: &[usize]) -> f64 {
    let mut cost = 0.0;
    for pair in order.windows(2) {
        cost += costs.cost(pair[0], pair[1]);
    }
    if endpoints == EndpointMode::RoundTrip && order.len() > 1 {
        cost += costs.cost(order[order.len() - 1], order[0]);
    }
    cost
}
