//! The costs of an instance. Every kind has its own type, so that code written once for any
//! [`Costs`] is compiled separately for each kind.

use std::fmt::Debug;
use std::marker::PhantomData;
use std::sync::atomic::AtomicBool;

use crate::error::Error;
use crate::rows::for_rows;

/// Cost access for algorithms, resolved at compile time.
pub(crate) trait Costs: Sync {
    /// What the metric does with distances. Means nothing for a matrix.
    type Rounding: Rounding;

    /// Whether [`cost`](Self::cost) is always the same in both directions between two cities.
    const SYMMETRIC: bool;

    /// Whether `cost` is only the mean of both directions, and [`skew`](Self::skew) says how they
    /// differ. The search may then reverse stretches of a tour, and pays for what that changes. Costs that
    /// wrap others have to pass both on.
    const SKEWED: bool = false;

    fn cities(&self) -> usize;

    /// The cost of travelling from one city to a different one, or the mean of both directions if the
    /// costs are [`SKEWED`](Self::SKEWED).
    fn cost(&self, from: usize, to: usize) -> f64;

    /// The same without city prices. Anything that is measured as a length needs this one.
    #[inline]
    fn cost_without_prices(&self, from: usize, to: usize) -> f64 {
        self.cost(from, to)
    }

    /// What going from one city to a different one costs more than `cost`. The way back costs as much
    /// less.
    #[inline]
    fn skew(&self, _from: usize, _to: usize) -> f64 {
        0.0
    }

    /// About the largest cost there is. Rounding errors grow with it.
    fn largest(&self) -> f64;

    /// What temperatures are measured in, if it is not the mean edge of the tour.
    #[inline]
    fn temperature_unit(&self) -> Option<f64> {
        None
    }

    /// Where the cities are, unless the costs come from a matrix. Leaves out the dummy city.
    fn coordinates(&self) -> Option<&[[f64; 2]]> {
        None
    }

    /// The edge that every tour has to contain, if there is one. The search never takes it out, and
    /// ignores what it costs. If the costs are [`SKEWED`](Self::SKEWED), tours go from its first city to
    /// its second one.
    #[inline]
    fn locked_edge(&self) -> Option<[usize; 2]> {
        None
    }

    #[inline]
    fn is_locked(&self, a: usize, b: usize) -> bool {
        self.locked_edge()
            .is_some_and(|edge| edge == [a, b] || edge == [b, a])
    }

    /// The city that only stands for a free end, if there is one. It is always the last city.
    #[inline]
    fn dummy_city(&self) -> Option<usize> {
        None
    }

    /// The number of cities without the dummy city.
    #[inline]
    fn real_cities(&self) -> usize {
        self.dummy_city().unwrap_or(self.cities())
    }
}

/// Costs calculated from coordinates whenever they are needed.
#[derive(Clone, Debug)]
pub(crate) struct Coordinates<R> {
    pub(crate) xy: Vec<[f64; 2]>,
    largest: f64,
    rounding: PhantomData<R>,
}

impl<R> Coordinates<R> {
    /// No two cities are farther apart than `largest`.
    pub(crate) fn new(xy: Vec<[f64; 2]>, largest: f64) -> Self {
        Self {
            xy,
            largest,
            rounding: PhantomData,
        }
    }

    /// The same cities with new numbers: city `i` is the one that was `order[i]`.
    pub(crate) fn renumbered(&self, order: &[usize]) -> Self {
        let xy = order.iter().map(|&city| self.xy[city]).collect();
        Self::new(xy, self.largest)
    }
}

impl<R: Rounding> Costs for Coordinates<R> {
    type Rounding = R;

    const SYMMETRIC: bool = true;

    fn cities(&self) -> usize {
        self.xy.len()
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        let ([x1, y1], [x2, y2]) = (self.xy[from], self.xy[to]);
        length::<R>([x1 - x2, y1 - y2])
    }

    fn largest(&self) -> f64 {
        self.largest
    }

    fn coordinates(&self) -> Option<&[[f64; 2]]> {
        Some(&self.xy)
    }
}

/// The cost between two cities whose x and y differ by this much. It never falls when one of the two
/// grows, not even through rounding.
#[inline]
pub(crate) fn length<R: Rounding>([width, height]: [f64; 2]) -> f64 {
    R::round((width * width + height * height).sqrt())
}

/// What a metric does with the straight-line distance.
pub(crate) trait Rounding: Sync {
    /// Whether all costs are whole numbers.
    const WHOLE: bool = true;

    fn round(distance: f64) -> f64;
}

#[derive(Clone, Debug)]
pub(crate) struct Unrounded;

#[derive(Clone, Debug)]
pub(crate) struct ToNearest;

#[derive(Clone, Debug)]
pub(crate) struct Up;

/// From 2^52 on, every `f64` is a whole number.
const ALWAYS_WHOLE: f64 = (1u64 << 52) as f64;

impl Rounding for Unrounded {
    const WHOLE: bool = false;

    #[inline]
    fn round(distance: f64) -> f64 {
        distance
    }
}

// Both go through `i64` because `f64::round` and `f64::ceil` are function calls in portable
// x86-64 builds.

impl Rounding for ToNearest {
    #[inline]
    fn round(distance: f64) -> f64 {
        if distance >= ALWAYS_WHOLE {
            return distance;
        }
        (distance + 0.5) as i64 as f64
    }
}

impl Rounding for Up {
    #[inline]
    fn round(distance: f64) -> f64 {
        if distance >= ALWAYS_WHOLE {
            return distance;
        }
        let down = distance as i64 as f64;
        if down < distance { down + 1.0 } else { down }
    }
}

/// Costs given by the user, row by row: `costs[from * cities + to]`. The diagonal holds whatever
/// the user passed.
#[derive(Clone, Debug)]
pub(crate) struct Matrix<const SYMMETRIC: bool> {
    pub(crate) costs: Vec<f64>,
    pub(crate) cities: usize,
    pub(crate) largest: f64,
}

/// How many costs are compared at once.
pub(crate) const AT_ONCE: usize = 8;

/// Groups of [`AT_ONCE`] numbers, and the rest. The compiler only calculates with several numbers at once if it
/// knows how many there are.
#[inline]
pub(crate) fn in_groups(numbers: &[f64]) -> (impl Iterator<Item = &[f64; AT_ONCE]>, &[f64]) {
    let groups = numbers.chunks_exact(AT_ONCE);
    let rest = groups.remainder();
    (
        groups.map(|group| group.try_into().expect("it has this size")),
        rest,
    )
}

/// Costs that come from a matrix and can be read a whole row at a time, which is much faster.
pub(crate) trait Rows: Costs {
    /// What the ways out of city `from` cost. Uses `space` if the matrix has no such row.
    fn row<'a>(&'a self, from: usize, space: &'a mut Vec<f64>) -> &'a [f64];

    /// What the cheapest way into each city costs. The ways out of city `ignored` do not count.
    fn cheapest_into(
        &self,
        ignored: Option<usize>,
        threads: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<f64>, Error> {
        let none = (vec![f64::INFINITY; self.cities()], Vec::new());
        let (_, parts) = for_rows(self.cities(), threads, stop, none, |(into, space), rows| {
            for from in rows.filter(|&from| Some(from) != ignored) {
                let row = self.row(from, space);
                for (to, (&cost, cheapest)) in row.iter().zip(&mut *into).enumerate() {
                    if to != from && cost < *cheapest {
                        *cheapest = cost;
                    }
                }
            }
        })?;
        let least = |a: Vec<f64>, b: Vec<f64>| a.iter().zip(&b).map(|(a, b)| a.min(*b)).collect();
        let parts = parts.into_iter().map(|(into, _)| into);
        Ok(parts.reduce(least).expect("there is at least one thread"))
    }

    /// What the cheapest way out of each city costs more than the cheapest one `into` the same city.
    fn cheapest_out_of(
        &self,
        into: &[f64],
        threads: usize,
        stop: &AtomicBool,
    ) -> Result<Vec<f64>, Error> {
        // Unlike `f64::min`, this is a single instruction, also for several numbers at once.
        let min = |a: f64, b: f64| if b < a { b } else { a };
        let (out_of, _) = for_rows(self.cities(), threads, stop, Vec::new(), |space, rows| {
            let cheapest = |from: usize| {
                let row = self.row(from, space);
                let mut least = [f64::INFINITY; AT_ONCE];
                for others in [0..from, from + 1..row.len()] {
                    let (costs, last) = in_groups(&row[others.clone()]);
                    let (into, into_last) = in_groups(&into[others]);
                    for (costs, into) in costs.zip(into) {
                        for i in 0..AT_ONCE {
                            least[i] = min(least[i], costs[i] - into[i]);
                        }
                    }
                    for (cost, into) in last.iter().zip(into_last) {
                        least[0] = min(least[0], cost - into);
                    }
                }
                least.into_iter().fold(f64::INFINITY, min)
            };
            rows.map(cheapest).collect::<Vec<_>>()
        })?;
        Ok(out_of.concat())
    }
}

impl<const SYMMETRIC: bool> Rows for Matrix<SYMMETRIC> {
    #[inline]
    fn row<'a>(&'a self, from: usize, _space: &'a mut Vec<f64>) -> &'a [f64] {
        &self.costs[from * self.cities..][..self.cities]
    }
}

impl<const SYMMETRIC: bool> Costs for Matrix<SYMMETRIC> {
    type Rounding = Unrounded;

    const SYMMETRIC: bool = SYMMETRIC;

    fn cities(&self) -> usize {
        self.cities
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        self.costs[from * self.cities + to]
    }

    fn largest(&self) -> f64 {
        self.largest
    }
}

/// Other costs plus the prices of both cities, for symmetric instances. They may be negative. Every
/// tour costs more by the same amount.
pub(crate) struct Priced<'a, C> {
    costs: &'a C,
    prices: Vec<f64>,
    largest: f64,
}

impl<'a, C: Costs> Priced<'a, C> {
    pub(crate) fn new(costs: &'a C, prices: Vec<f64>) -> Self {
        let largest_price = prices.iter().fold(0.0, |a: f64, b| a.max(b.abs()));
        Self {
            costs,
            prices,
            largest: costs.largest() + 2.0 * largest_price,
        }
    }
}

impl<C: Costs> Costs for Priced<'_, C> {
    type Rounding = C::Rounding;

    const SYMMETRIC: bool = C::SYMMETRIC;

    fn cities(&self) -> usize {
        self.costs.cities()
    }

    #[inline]
    fn cost(&self, from: usize, to: usize) -> f64 {
        // Adding the prices first rounds the same way in both directions.
        self.costs.cost(from, to) + (self.prices[from] + self.prices[to])
    }

    #[inline]
    fn cost_without_prices(&self, from: usize, to: usize) -> f64 {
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
        self.costs.locked_edge()
    }

    #[inline]
    fn dummy_city(&self) -> Option<usize> {
        self.costs.dummy_city()
    }
}

/// The costs of any instance. [`with_costs`] gets from here to one of the types above.
#[derive(Clone, Debug)]
pub(crate) enum AnyCosts {
    Euclidean(Coordinates<Unrounded>),
    Rounded(Coordinates<ToNearest>),
    RoundedUp(Coordinates<Up>),
    Symmetric(Matrix<true>),
    Asymmetric(Matrix<false>),
}

/// `with_costs!(&instance.costs, costs => f(costs))` compiles `f` for every kind of costs and
/// calls the right one.
macro_rules! with_costs {
    ($any:expr, $costs:ident => $body:expr) => {
        match $any {
            $crate::costs::AnyCosts::Euclidean($costs) => $body,
            $crate::costs::AnyCosts::Rounded($costs) => $body,
            $crate::costs::AnyCosts::RoundedUp($costs) => $body,
            $crate::costs::AnyCosts::Symmetric($costs) => $body,
            $crate::costs::AnyCosts::Asymmetric($costs) => $body,
        }
    };
}
pub(crate) use with_costs;
