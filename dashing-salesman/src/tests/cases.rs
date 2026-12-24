//! What the tests share: seeded random instances of every kind, and checks that use nothing but
//! the plain definition of a tour and its cost.

use std::ops::RangeInclusive;

use crate::{EndpointMode, Instance, Metric, Trip};

/// Raises the number of random instances for the long run before a release.
const REPEATS_VARIABLE: &str = "DASHING_SALESMAN_TEST_REPEATS";
const DEFAULT_REPEATS: u64 = 5;

/// An instance with its costs worked out independently of the crate.
pub struct Case {
    /// Says how to find the case again. Belongs in every failure message.
    pub name: String,
    pub instance: Instance,
    pub endpoints: EndpointMode,
    /// `costs[from][to]`. The diagonal is NaN and must never be read.
    pub costs: Vec<Vec<f64>>,
}

/// Runs `test` on random instances of every kind, metric and endpoint mode, for each number of
/// cities in `sizes`. They include all special cases in the spec: cities in one place, duplicates,
/// cities on a line, ties and missing connections at 1e9.
pub fn for_each_case(sizes: RangeInclusive<usize>, test: impl Fn(&Case)) {
    let repeats = std::env::var(REPEATS_VARIABLE).map_or(DEFAULT_REPEATS, |repeats| {
        repeats
            .parse()
            .unwrap_or_else(|_| panic!("{REPEATS_VARIABLE} is {repeats:?}, not a whole number"))
    });
    for repeat in 0..repeats {
        for cities in sizes.clone() {
            let mut random = Random((repeat << 32) | cities as u64);
            for endpoints in random_endpoints(&mut random, cities) {
                let name =
                    |kind: &str| format!("{kind}, {cities} cities, {endpoints:?}, repeat {repeat}");
                for (kind, place) in COORDINATE_KINDS {
                    let xy: Vec<_> = (0..cities).map(|_| place(&mut random)).collect();
                    for metric in [Metric::Euclidean, Metric::Rounded, Metric::RoundedUp] {
                        let name = name(&format!("{kind}, {metric:?}"));
                        test(&Case::from_coordinates(name, &xy, metric, endpoints));
                    }
                }
                for (kind, cost) in MATRIX_KINDS {
                    for symmetric in [true, false] {
                        let mut costs = vec![vec![f64::NAN; cities]; cities];
                        for a in 0..cities {
                            for b in 0..a {
                                costs[a][b] = cost(&mut random);
                                costs[b][a] = if symmetric {
                                    costs[a][b]
                                } else {
                                    cost(&mut random)
                                };
                            }
                        }
                        let name = name(&format!("{kind}, symmetric: {symmetric}"));
                        test(&Case::from_matrix(name, costs, endpoints));
                    }
                }
            }
        }
    }
}

type Kind<T> = (&'static str, fn(&mut Random) -> T);

const COORDINATE_KINDS: [Kind<[f64; 2]>; 5] = [
    ("anywhere", |r| [r.up_to(100.0), r.up_to(100.0)]),
    ("on a small grid with duplicates", |r| {
        [r.whole(3), r.whole(3)]
    }),
    ("on a line", |r| {
        let x = r.whole(20);
        [x, 2.0 * x]
    }),
    ("in one place", |_| [3.5, -1.0]),
    ("in four clusters", |r| {
        [
            1e3 * r.whole(2) + r.up_to(10.0),
            1e3 * r.whole(2) + r.up_to(10.0),
        ]
    }),
];

const MATRIX_KINDS: [Kind<f64>; 3] = [
    ("fractional costs", |r| r.up_to(100.0)),
    ("many ties", |r| r.whole(4)),
    ("missing connections", |r| {
        if r.whole(3) == 0.0 {
            1e9
        } else {
            1.0 + r.whole(100)
        }
    }),
];

fn random_endpoints(random: &mut Random, cities: usize) -> [EndpointMode; 4] {
    let mut city = || random.whole(cities) as usize;
    let start = city();
    let mut end = city();
    while end == start && cities > 1 {
        end = city();
    }
    [
        EndpointMode::RoundTrip,
        EndpointMode::FixedStartAndEnd { start, end },
        EndpointMode::FixedStart { start },
        EndpointMode::FreeEnds,
    ]
}

impl Case {
    fn from_coordinates(
        name: String,
        xy: &[[f64; 2]],
        metric: Metric,
        endpoints: EndpointMode,
    ) -> Self {
        let cost = |a: usize, b: usize| {
            if a == b {
                return f64::NAN;
            }
            let distance = ((xy[a][0] - xy[b][0]).powi(2) + (xy[a][1] - xy[b][1]).powi(2)).sqrt();
            match metric {
                Metric::Euclidean => distance,
                Metric::Rounded => distance.round(),
                Metric::RoundedUp => distance.ceil(),
            }
        };
        let cities = 0..xy.len();
        Self {
            instance: Instance::from_coordinates(xy.to_vec(), metric, endpoints).expect(&name),
            costs: cities
                .clone()
                .map(|a| cities.clone().map(|b| cost(a, b)).collect())
                .collect(),
            name,
            endpoints,
        }
    }

    pub fn from_matrix(name: String, costs: Vec<Vec<f64>>, endpoints: EndpointMode) -> Self {
        Self {
            instance: Instance::from_matrix(costs.concat(), endpoints).expect(&name),
            name,
            endpoints,
            costs,
        }
    }

    pub fn symmetric(&self) -> bool {
        let cities = self.costs.len();
        (0..cities).all(|a| (0..a).all(|b| self.costs[a][b] == self.costs[b][a]))
    }

    pub fn cost(&self, order: &[usize]) -> f64 {
        let mut cost = 0.0;
        for i in 1..order.len() {
            cost += self.costs[order[i - 1]][order[i]];
        }
        if self.endpoints == EndpointMode::RoundTrip && order.len() > 1 {
            cost += self.costs[order[order.len() - 1]][order[0]];
        }
        cost
    }

    /// The lowest cost of all orders with the right ends, found by trying each of them.
    /// Meant for at most 8 cities.
    pub fn brute_force(&self) -> f64 {
        let mut lowest = f64::INFINITY;
        for_each_permutation(&mut (0..self.costs.len()).collect(), 0, &mut |order| {
            if self.has_right_ends(order) {
                lowest = lowest.min(self.cost(order));
            }
        });
        lowest
    }

    /// Fails unless `trip` visits every city once, has the right ends, comes in the promised form
    /// and states its true cost.
    pub fn check(&self, trip: &Trip) {
        let Self { name, .. } = self;
        let order = &trip.order;
        let mut cities = order.clone();
        cities.sort_unstable();
        assert!(
            cities.into_iter().eq(0..self.costs.len()),
            "{name}: {order:?}"
        );
        assert!(self.has_right_ends(order), "{name}: {order:?}");
        if self.symmetric() {
            match self.endpoints {
                EndpointMode::RoundTrip if order.len() > 1 => {
                    assert!(order[1] <= order[order.len() - 1], "{name}: {order:?}")
                }
                EndpointMode::FreeEnds => {
                    assert!(order[0] <= order[order.len() - 1], "{name}: {order:?}")
                }
                _ => {}
            }
        }
        assert_close(trip.cost, self.cost(order), name);
    }

    pub fn has_right_ends(&self, order: &[usize]) -> bool {
        match self.endpoints {
            EndpointMode::RoundTrip => order[0] == 0,
            EndpointMode::FixedStartAndEnd { start, end } => {
                order[0] == start && order[order.len() - 1] == end
            }
            EndpointMode::FixedStart { start } => order[0] == start,
            EndpointMode::FreeEnds => true,
        }
    }
}

/// Fails unless the costs are equal apart from rounding errors.
pub fn assert_close(actual: f64, expected: f64, name: &str) {
    assert!(
        (actual - expected).abs() <= 1e-12 * expected,
        "{name}: cost is {actual}, expected {expected}"
    );
}

pub fn for_each_permutation(
    order: &mut Vec<usize>,
    settled: usize,
    visit: &mut impl FnMut(&[usize]),
) {
    if settled == order.len() {
        return visit(order);
    }
    for i in settled..order.len() {
        order.swap(settled, i);
        for_each_permutation(order, settled + 1, visit);
        order.swap(settled, i);
    }
}

/// SplitMix64.
pub struct Random(pub u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A fractional number from 0 to `limit`.
    pub fn up_to(&mut self, limit: f64) -> f64 {
        limit * (self.next() as f64 / u64::MAX as f64)
    }

    /// One of the `count` whole numbers from 0.
    pub fn whole(&mut self, count: usize) -> f64 {
        (self.next() % count as u64) as f64
    }
}
