use std::sync::atomic::AtomicBool;

use crate::error::{Error, check_stop};
use crate::instance::{EndpointMode, Instance};
use crate::trip::Trip;

/// Where a constructive heuristic begins building. Only [`First`](Self::First) works if the
/// start is fixed, because building then begins there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InitialCity {
    /// City 0, or the fixed start.
    #[default]
    First,
    /// The given city. In a path with free ends it may end up anywhere.
    City(usize),
    /// Every city in turn, keeping the cheapest result.
    All,
}

impl Instance {
    /// Calls `build` for each initial city that `initial_city` stands for, and returns the
    /// cheapest result, the earliest one among equals.
    pub(crate) fn over_initial_cities(
        &self,
        initial_city: InitialCity,
        stop: &AtomicBool,
        build: impl Fn(usize) -> Result<Vec<usize>, Error>,
    ) -> Result<Trip, Error> {
        check_stop(stop)?;
        let cities = self.cities();
        let fixed = match self.endpoints {
            EndpointMode::FixedStart { start } | EndpointMode::FixedStartAndEnd { start, .. } => {
                Some(start)
            }
            EndpointMode::RoundTrip | EndpointMode::FreeEnds => None,
        };
        if fixed.is_some() && initial_city != InitialCity::First {
            return Err(Error::Invalid(
                "initial_city cannot be passed when the start is fixed, because building begins \
                 there"
                    .into(),
            ));
        }
        let first = match initial_city {
            InitialCity::First => fixed.unwrap_or(0),
            InitialCity::City(city) if city >= cities => {
                return Err(Error::Invalid(format!(
                    "initial_city is {city}, but the cities are numbered 0 to {}",
                    cities - 1
                )));
            }
            InitialCity::City(city) => city,
            InitialCity::All => 0,
        };
        let mut best = self.trip(build(first)?);
        if initial_city == InitialCity::All {
            for city in 1..cities {
                let trip = self.trip(build(city)?);
                if trip.cost < best.cost {
                    best = trip;
                }
            }
        }
        Ok(best)
    }
}
