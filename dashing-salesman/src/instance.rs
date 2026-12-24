use crate::costs::{AnyCosts, Coordinates, Costs, Matrix, with_costs};
use crate::error::Error;

/// Two costs count as equal if they differ by at most this share of the larger one.
const SYMMETRY_TOLERANCE: f64 = 1e-12;

/// How to calculate costs from coordinates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    /// The straight-line distance.
    Euclidean,
    /// The straight-line distance, rounded to the nearest whole number (`EUC_2D` in TSPLIB).
    Rounded,
    /// The straight-line distance, rounded up to a whole number (`CEIL_2D` in TSPLIB).
    RoundedUp,
}

/// Which ends of the trip are prescribed.
///
/// There is no mode for a free start and a fixed end. Use [`FixedStart`](Self::FixedStart) with
/// that city, transpose the matrix if it is asymmetric, and reverse the resulting order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointMode {
    /// A tour, which returns to its first city.
    RoundTrip,
    /// A path between two given cities.
    FixedStartAndEnd { start: usize, end: usize },
    /// A path that begins at a given city and may end anywhere.
    FixedStart { start: usize },
    /// A path that may begin and end anywhere.
    FreeEnds,
}

impl EndpointMode {
    /// The same ends after city `i` became the one that was `order[i]`.
    pub(crate) fn renumbered(self, order: &[usize]) -> Self {
        let new = |city| {
            let place = order.iter().position(|&other| other == city);
            place.expect("an order visits every city")
        };
        match self {
            Self::RoundTrip | Self::FreeEnds => self,
            Self::FixedStart { start } => Self::FixedStart { start: new(start) },
            Self::FixedStartAndEnd { start, end } => Self::FixedStartAndEnd {
                start: new(start),
                end: new(end),
            },
        }
    }
}

/// A set of cities, the cost of travelling between each pair, and an endpoint mode.
///
/// Every method that searches takes a stop flag. Setting it from another thread ends the call
/// with [`Error::Stopped`].
#[derive(Clone, Debug)]
pub struct Instance {
    pub(crate) costs: AnyCosts,
    pub(crate) endpoints: EndpointMode,
}

impl Instance {
    /// Creates an instance from the x and y of each city. `metric` says how costs follow from
    /// them, and `endpoints` which ends of the trip are prescribed.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if there are no cities, a coordinate is not finite, the cities are so
    /// far apart that a tour's total would overflow, or `endpoints` names a city that does not
    /// exist or has the same start and end with 2 or more cities.
    pub fn from_coordinates(
        xy: Vec<[f64; 2]>,
        metric: Metric,
        endpoints: EndpointMode,
    ) -> Result<Self, Error> {
        check_endpoints(endpoints, xy.len())?;
        let mut lowest = [f64::INFINITY; 2];
        let mut highest = [f64::NEG_INFINITY; 2];
        for (city, position) in xy.iter().enumerate() {
            for axis in 0..2 {
                let value = position[axis];
                if !value.is_finite() {
                    let axis = ["x", "y"][axis];
                    return invalid(format!("{axis} of city {city} is {value}"));
                }
                lowest[axis] = lowest[axis].min(value);
                highest[axis] = highest[axis].max(value);
            }
        }
        let (width, height) = (highest[0] - lowest[0], highest[1] - lowest[1]);
        let farthest = (width * width + height * height).sqrt();
        if !(farthest * xy.len() as f64).is_finite() {
            return invalid("the cities are so far apart that a tour's total would overflow");
        }
        let costs = match metric {
            Metric::Euclidean => AnyCosts::Euclidean(Coordinates::new(xy, farthest)),
            Metric::Rounded => AnyCosts::Rounded(Coordinates::new(xy, farthest)),
            Metric::RoundedUp => AnyCosts::RoundedUp(Coordinates::new(xy, farthest)),
        };
        Ok(Self { costs, endpoints })
    }

    /// Creates an instance from a square matrix, given row by row: the cost of travelling from
    /// city `a` to city `b` is at `a * cities + b`. The diagonal is never read.
    ///
    /// For a missing connection, enter a large finite cost. `endpoints` says which ends of the
    /// trip are prescribed.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if the number of costs is not a square, there are no cities, a cost is
    /// NaN, infinite, negative or so large that a tour's total would overflow, or `endpoints`
    /// names a city that does not exist or has the same start and end with 2 or more cities.
    pub fn from_matrix(mut costs: Vec<f64>, endpoints: EndpointMode) -> Result<Self, Error> {
        let cities = costs.len().isqrt();
        if cities * cities != costs.len() {
            return invalid(format!(
                "the matrix has {} costs, which does not make a square",
                costs.len()
            ));
        }
        check_endpoints(endpoints, cities)?;
        let mut largest = 0.0;
        for from in 0..cities {
            for to in 0..cities {
                let cost = costs[from * cities + to];
                if from == to {
                    continue;
                }
                if cost >= 0.0 && (cost * cities as f64).is_finite() {
                    largest = cost.max(largest);
                    continue;
                }
                let problem = if cost.is_finite() && cost >= 0.0 {
                    ", so large that a tour's total would overflow"
                } else if cost == f64::INFINITY {
                    ". For a missing connection, enter a large finite cost"
                } else if cost < 0.0 {
                    ", but costs must not be negative"
                } else {
                    ""
                };
                return invalid(format!(
                    "cost from city {from} to city {to} is {cost}{problem}"
                ));
            }
        }
        let symmetric = (0..cities).all(|a| {
            (0..a).all(|b| {
                let (there, back) = (costs[a * cities + b], costs[b * cities + a]);
                (there - back).abs() <= SYMMETRY_TOLERANCE * there.max(back)
            })
        });
        let costs = if symmetric {
            for a in 0..cities {
                for b in 0..a {
                    costs[a * cities + b] = costs[b * cities + a];
                }
            }
            AnyCosts::Symmetric(Matrix {
                costs,
                cities,
                largest,
            })
        } else {
            AnyCosts::Asymmetric(Matrix {
                costs,
                cities,
                largest,
            })
        };
        Ok(Self { costs, endpoints })
    }

    /// Whether travelling from A to B always costs the same as from B to A. Costs in a matrix
    /// count as the same if they differ by at most a relative 1e-12.
    pub fn symmetric(&self) -> bool {
        fn symmetric<C: Costs>(_: &C) -> bool {
            C::SYMMETRIC
        }
        with_costs!(&self.costs, costs => symmetric(costs))
    }

    pub(crate) fn cities(&self) -> usize {
        with_costs!(&self.costs, costs => costs.cities())
    }
}

fn invalid<T>(message: impl Into<String>) -> Result<T, Error> {
    Err(Error::Invalid(message.into()))
}

fn check_endpoints(endpoints: EndpointMode, cities: usize) -> Result<(), Error> {
    if cities == 0 {
        return invalid("an instance needs at least 1 city, but there are 0");
    }
    let (start, end) = match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => (None, None),
        EndpointMode::FixedStart { start } => (Some(start), None),
        EndpointMode::FixedStartAndEnd { start, end } => (Some(start), Some(end)),
    };
    for (name, city) in [("start", start), ("end", end)] {
        if let Some(city) = city.filter(|&city| city >= cities) {
            return invalid(format!(
                "{name} is {city}, but the cities are numbered 0 to {}",
                cities - 1
            ));
        }
    }
    match start {
        Some(city) if start == end && cities > 1 => invalid(format!(
            "start and end are both {city}, but must differ in a path with 2 or more cities"
        )),
        _ => Ok(()),
    }
}
