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
    pub fn swap(&self, order: &[usize], rule: Move, stop: &AtomicBool) -> Result<Trip, Error> {
        self.improve(Kind::Swap, order, rule, stop)
    }

    /// Reverses a stretch of `order` until no reversal helps. Fixed cities never move.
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
    let edges = n - usize::from(endpoints != EndpointMode::RoundTrip);
    let (low, high) = movable(endpoints, n);
    loop {
        let mut best = (tolerance, None);
        'pairs: for j in low..high {
            check_stop(stop)?;
            for i in low..j {
                // The edges at both positions, by the position they leave from.
                let touched = [(i + n - 1) % n, i, (j + n - 1) % n, j];
                let around = |order: &[usize]| -> f64 {
                    (0..4)
                        .filter(|&k| touched[k] < edges && !touched[..k].contains(&touched[k]))
                        .map(|k| costs.cost(order[touched[k]], order[(touched[k] + 1) % n]))
                        .sum()
                };
                let before = around(order);
                order.swap(i, j);
                let gain = before - around(order);
                order.swap(i, j);
                if gain > best.0 {
                    best = (gain, Some((i, j)));
                    if rule == Move::First {
                        break 'pairs;
                    }
                }
            }
        }
        let Some((i, j)) = best.1 else {
            return Ok(());
        };
        order.swap(i, j);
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
    let edges = n - usize::from(!round);
    let (low, high) = movable(endpoints, n);
    // Running totals of the edges up to each position, along the order and against it. With
    // symmetric costs both are the same, and they stay unused.
    // shortcut: their rounding errors grow with the total, which could matter against the
    // tolerance for very many cities and very uneven asymmetric costs.
    let mut along = vec![0.0; n];
    let mut against = vec![0.0; n];
    loop {
        let (mut total, mut total_against) = (0.0, 0.0);
        if !C::SYMMETRIC {
            for k in 0..edges {
                (along[k], against[k]) = (total, total_against);
                total += costs.cost(order[k], order[(k + 1) % n]);
                total_against += costs.cost(order[(k + 1) % n], order[k]);
            }
            if !round {
                (along[n - 1], against[n - 1]) = (total, total_against);
            }
        }
        // The gain, the stretch, and whether to turn the whole order around afterwards.
        let mut best = (tolerance, None);
        'stretches: for j in low..high {
            check_stop(stop)?;
            for i in low..j {
                let (first, last) = (order[i], order[j]);
                let before = (round || i > 0).then(|| order[(i + n - 1) % n]);
                let after = (round || j < n - 1).then(|| order[(j + 1) % n]);
                let whole = i == 0 && j == n - 1;
                let (inside, inside_against) = if C::SYMMETRIC {
                    (0.0, 0.0)
                } else {
                    (along[j] - along[i], against[j] - against[i])
                };
                let gain = if whole {
                    if C::SYMMETRIC {
                        0.0
                    } else {
                        total - total_against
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
                    if rule == Move::First {
                        break 'stretches;
                    }
                }
                // Reversing the rest of a round trip instead. A rest of one city would not change.
                if !C::SYMMETRIC && round && j - i + 2 < n {
                    let (a, d) = (order[(i + n - 1) % n], order[(j + 1) % n]);
                    let new =
                        total_against - inside_against - costs.cost(first, a) - costs.cost(d, last)
                            + inside
                            + costs.cost(d, first)
                            + costs.cost(last, a);
                    if total - new > best.0 {
                        best = (total - new, Some((i, j, true)));
                        if rule == Move::First {
                            break 'stretches;
                        }
                    }
                }
            }
        }
        let Some((i, j, turn)) = best.1 else {
            return Ok(());
        };
        order[i..=j].reverse();
        if turn {
            order.reverse();
        }
    }
}
