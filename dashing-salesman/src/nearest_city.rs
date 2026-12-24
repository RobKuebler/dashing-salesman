use std::sync::atomic::AtomicBool;

use crate::costs::{Costs, with_costs};
use crate::error::{Error, check_stop};
use crate::initial_city::InitialCity;
use crate::instance::{EndpointMode, Instance};
use crate::trip::Trip;

impl Instance {
    /// Builds a tour or path by going to the nearest unvisited city, the lowest-numbered one
    /// among equals. A fixed end comes last.
    ///
    /// `initial_city` is where building begins. Returns the trip. Setting `stop` from another
    /// thread ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if `initial_city` names a city that does not exist, or is not
    /// [`InitialCity::First`] although the start is fixed. [`Error::Stopped`] if `stop` was set.
    pub fn nearest_city(
        &self,
        initial_city: InitialCity,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        with_costs!(&self.costs, costs => self.over_initial_cities(
            initial_city,
            stop,
            |first| nearest_city(costs, self.endpoints, first, stop),
        ))
    }
}

fn nearest_city<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    first: usize,
    stop: &AtomicBool,
) -> Result<Vec<usize>, Error> {
    let end = match endpoints {
        EndpointMode::FixedStartAndEnd { end, .. } if end != first => Some(end),
        _ => None,
    };
    // In no particular order, so that taking one out is cheap.
    let mut outside: Vec<usize> = (0..costs.cities())
        .filter(|&city| city != first && Some(city) != end)
        .collect();
    let mut order = vec![first];
    let mut from = first;
    while !outside.is_empty() {
        check_stop(stop)?;
        let mut nearest = (f64::INFINITY, usize::MAX, 0);
        for (i, &city) in outside.iter().enumerate() {
            let cost = costs.cost(from, city);
            if cost < nearest.0 || (cost == nearest.0 && city < nearest.1) {
                nearest = (cost, city, i);
            }
        }
        from = nearest.1;
        outside.swap_remove(nearest.2);
        order.push(from);
    }
    order.extend(end);
    Ok(order)
}
