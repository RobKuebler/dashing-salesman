//! The two improvement heuristics, `swap` and `two_opt`.

use std::sync::atomic::AtomicBool;

use crate::costs::{AnyCosts, Costs, with_costs};
use crate::error::{Error, check_stop};
use crate::instance::{EndpointMode, Instance};
use crate::trip::{Trip, order_cost};

/// Which improving move an improvement heuristic takes in each step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    /// The one that gains the most.
    Best,
    /// The first one found.
    First,
}

#[derive(Clone, Copy)]
enum Kind {
    Swap,
    TwoOpt,
}

impl Instance {
    /// Exchanges two cities of `order` until no exchange helps. Fixed cities never move.
    ///
    /// `order` holds every city exactly once and fits the fixed ends. `rule` says which improving
    /// exchange to take in each step. Returns the improved trip. Setting `stop` from another thread
    /// ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if `order` does not fit the instance, and [`Error::Stopped`] if `stop`
    /// was set.
    pub fn swap(&self, order: &[usize], rule: Move, stop: &AtomicBool) -> Result<Trip, Error> {
        self.improve(Kind::Swap, order, rule, stop)
    }

    /// Reverses a stretch of `order` until no reversal helps. Fixed cities never move.
    ///
    /// `order` holds every city exactly once and fits the fixed ends. `rule` says which improving
    /// reversal to take in each step. Returns the improved trip. Setting `stop` from another thread
    /// ends the call.
    ///
    /// # Errors
    ///
    /// [`Error::Invalid`] if `order` does not fit the instance, and [`Error::Stopped`] if `stop`
    /// was set.
    pub fn two_opt(&self, order: &[usize], rule: Move, stop: &AtomicBool) -> Result<Trip, Error> {
        self.improve(Kind::TwoOpt, order, rule, stop)
    }

    fn improve(
        &self,
        kind: Kind,
        order: &[usize],
        rule: Move,
        stop: &AtomicBool,
    ) -> Result<Trip, Error> {
        check_order(order, self.cities(), self.endpoints)?;
        check_stop(stop)?;
        let mut order = order.to_vec();
        if order.len() > 1 {
            let largest = largest_cost(&self.costs);
            with_costs!(&self.costs, costs => {
                let edges = order.len() - usize::from(self.endpoints != EndpointMode::RoundTrip);
                let mean = order_cost(costs, self.endpoints, &order) / edges as f64;
                let tolerance = f64::max(1e-7 * mean, 1e-12 * largest);
                match kind {
                    Kind::Swap => swap(costs, self.endpoints, &mut order, rule, tolerance, stop),
                    Kind::TwoOpt => two_opt(costs, self.endpoints, &mut order, rule, tolerance, stop),
                }
            })?;
        }
        Ok(self.trip(order))
    }
}

fn check_order(order: &[usize], cities: usize, endpoints: EndpointMode) -> Result<(), Error> {
    let invalid = |message| Err(Error::Invalid(message));
    let mut seen = vec![false; cities];
    for &city in order {
        if city >= cities {
            return invalid(format!(
                "order contains city {city}, but the cities are numbered 0 to {}",
                cities - 1
            ));
        }
        if std::mem::replace(&mut seen[city], true) {
            return invalid(format!("city {city} appears twice in order"));
        }
    }
    if let Some(city) = seen.iter().position(|&seen| !seen) {
        return invalid(format!("city {city} is missing from order"));
    }
    let (start, end) = match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => (None, None),
        EndpointMode::FixedStart { start } => (Some(start), None),
        EndpointMode::FixedStartAndEnd { start, end } => (Some(start), Some(end)),
    };
    for (verb, name, wanted, got) in [
        ("begins", "start", start, order[0]),
        ("ends", "end", end, order[cities - 1]),
    ] {
        if let Some(wanted) = wanted.filter(|&wanted| wanted != got) {
            return invalid(format!(
                "order {verb} at city {got}, but the path's {name} is city {wanted}"
            ));
        }
    }
    Ok(())
}

/// The largest cost, or for coordinates the diagonal of the box around all cities.
fn largest_cost(costs: &AnyCosts) -> f64 {
    let (matrix, cities) = match costs {
        AnyCosts::Euclidean(c) => return diagonal(&c.xy),
        AnyCosts::Rounded(c) => return diagonal(&c.xy),
        AnyCosts::RoundedUp(c) => return diagonal(&c.xy),
        AnyCosts::Symmetric(m) => (&m.costs, m.cities),
        AnyCosts::Asymmetric(m) => (&m.costs, m.cities),
    };
    // `step_by` skips the diagonal, which may hold anything.
    (matrix.iter().enumerate())
        .filter(|(i, _)| i % (cities + 1) != 0)
        .fold(0.0, |largest, (_, &cost)| largest.max(cost))
}

fn diagonal(xy: &[[f64; 2]]) -> f64 {
    let side = |axis: usize| {
        let values = xy.iter().map(|city| city[axis]);
        values.clone().fold(f64::NEG_INFINITY, f64::max) - values.fold(f64::INFINITY, f64::min)
    };
    side(0).hypot(side(1))
}

/// The positions whose cities may move.
fn movable(endpoints: EndpointMode, cities: usize) -> (usize, usize) {
    match endpoints {
        EndpointMode::RoundTrip | EndpointMode::FreeEnds => (0, cities),
        EndpointMode::FixedStart { .. } => (1, cities),
        EndpointMode::FixedStartAndEnd { .. } => (1, cities - 1),
    }
}

/// `order` has at least 2 cities.
fn swap<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    order: &mut [usize],
    rule: Move,
    tolerance: f64,
    stop: &AtomicBool,
) -> Result<(), Error> {
    let n = order.len();
    let round = endpoints == EndpointMode::RoundTrip;
    // A round trip of 2 cities stays the same, and both its cities are each other's neighbours
    // twice.
    if round && n == 2 {
        return Ok(());
    }
    let (low, high) = movable(endpoints, n);
    loop {
        let mut best = (tolerance, None);
        let mut moved = false;
        for j in low..high {
            check_stop(stop)?;
            for i in low..j {
                // `x` comes before `y`. At the closing edge, the last position comes before the
                // first one.
                let closing = round && i == 0 && j == n - 1;
                let (x, y) = if closing { (j, i) } else { (i, j) };
                let (a, b) = (order[x], order[y]);
                let mut gain = if closing || j == i + 1 {
                    costs.cost(a, b) - costs.cost(b, a)
                } else {
                    let (after_a, before_b) = (order[i + 1], order[j - 1]);
                    costs.cost(a, after_a) - costs.cost(b, after_a) + costs.cost(before_b, b)
                        - costs.cost(before_b, a)
                };
                if round || x > 0 {
                    let before_a = order[(x + n - 1) % n];
                    gain += costs.cost(before_a, a) - costs.cost(before_a, b);
                }
                if round || y < n - 1 {
                    let after_b = order[(y + 1) % n];
                    gain += costs.cost(b, after_b) - costs.cost(a, after_b);
                }
                if gain > best.0 {
                    if rule == Move::First {
                        order.swap(i, j);
                        moved = true;
                    } else {
                        best = (gain, Some((i, j)));
                    }
                }
            }
        }
        match best.1 {
            Some((i, j)) => order.swap(i, j),
            None if !moved => return Ok(()),
            None => {}
        }
    }
}

/// The running totals of the edges up to each position, along the order and against it, and the
/// totals of all edges. With symmetric costs both directions are the same, and all stay unused.
// shortcut: their rounding errors grow with the total, which could matter against the tolerance
// for very many cities and very uneven asymmetric costs.
struct Totals {
    along: Vec<f64>,
    against: Vec<f64>,
    total: f64,
    total_against: f64,
}

impl Totals {
    /// Brings the totals up to date after `order` has changed at position `changed` or later.
    fn update<C: Costs>(&mut self, costs: &C, order: &[usize], round: bool, changed: usize) {
        if C::SYMMETRIC {
            return;
        }
        let n = order.len();
        let from = changed.saturating_sub(1);
        let (mut total, mut total_against) = (self.along[from], self.against[from]);
        for k in from..n - usize::from(!round) {
            (self.along[k], self.against[k]) = (total, total_against);
            total += costs.cost(order[k], order[(k + 1) % n]);
            total_against += costs.cost(order[(k + 1) % n], order[k]);
        }
        if !round {
            (self.along[n - 1], self.against[n - 1]) = (total, total_against);
        }
        (self.total, self.total_against) = (total, total_against);
    }

    /// Reverses the stretch from `i` to `j`, and with `turn` then the whole order.
    fn reverse<C: Costs>(
        &mut self,
        costs: &C,
        order: &mut [usize],
        round: bool,
        (i, j, turn): (usize, usize, bool),
    ) {
        order[i..=j].reverse();
        if turn {
            order.reverse();
        }
        self.update(costs, order, round, if turn { 0 } else { i });
    }
}

/// `order` has at least 2 cities.
fn two_opt<C: Costs>(
    costs: &C,
    endpoints: EndpointMode,
    order: &mut [usize],
    rule: Move,
    tolerance: f64,
    stop: &AtomicBool,
) -> Result<(), Error> {
    let n = order.len();
    let round = endpoints == EndpointMode::RoundTrip;
    let (low, high) = movable(endpoints, n);
    let mut totals = Totals {
        along: vec![0.0; n],
        against: vec![0.0; n],
        total: 0.0,
        total_against: 0.0,
    };
    totals.update(costs, order, round, 0);
    loop {
        // The gain, the stretch, and whether to turn the whole order around afterwards.
        let mut best = (tolerance, None);
        let mut moved = false;
        for j in low..high {
            check_stop(stop)?;
            for i in low..j {
                let (first, last) = (order[i], order[j]);
                let before = (round || i > 0).then(|| order[(i + n - 1) % n]);
                let after = (round || j < n - 1).then(|| order[(j + 1) % n]);
                let whole = i == 0 && j == n - 1;
                let (inside, inside_against) = if C::SYMMETRIC {
                    (0.0, 0.0)
                } else {
                    (
                        totals.along[j] - totals.along[i],
                        totals.against[j] - totals.against[i],
                    )
                };
                let gain = if whole {
                    if C::SYMMETRIC {
                        0.0
                    } else {
                        totals.total - totals.total_against
                    }
                } else {
                    let mut gain = inside - inside_against;
                    if let Some(a) = before {
                        gain += costs.cost(a, first) - costs.cost(a, last);
                    }
                    if let Some(d) = after {
                        gain += costs.cost(last, d) - costs.cost(first, d);
                    }
                    gain
                };
                if gain > best.0 {
                    best = (gain, Some((i, j, false)));
                }
                // Reversing the rest of a round trip instead. A rest of one city would not change.
                // With `First`, a reversal of the stretch itself goes first.
                let taken = rule == Move::First && best.1.is_some();
                if !C::SYMMETRIC && round && j - i + 2 < n && !taken {
                    let (a, d) = (order[(i + n - 1) % n], order[(j + 1) % n]);
                    let new = totals.total_against
                        - inside_against
                        - costs.cost(first, a)
                        - costs.cost(d, last)
                        + inside
                        + costs.cost(d, first)
                        + costs.cost(last, a);
                    if totals.total - new > best.0 {
                        best = (totals.total - new, Some((i, j, true)));
                    }
                }
                if let Some(reversal) = best.1.filter(|_| rule == Move::First) {
                    totals.reverse(costs, order, round, reversal);
                    best = (tolerance, None);
                    moved = true;
                }
            }
        }
        match best.1 {
            Some(reversal) => totals.reverse(costs, order, round, reversal),
            None if !moved => return Ok(()),
            None => {}
        }
    }
}
