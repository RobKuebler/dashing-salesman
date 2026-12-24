use std::sync::atomic::AtomicBool;

use crate::costs::Matrix;
use crate::error::{Error, check_stop};

/// A few arcs of each city, as their cost with prices and the city at the other end. The cheapest
/// comes first.
type ArcsByCity = Vec<Vec<(f64, u32)>>;

/// The cheapest arcs of each city in a matrix.
///
/// Many arcs can cost the same. Always taking those with the lowest city numbers would send all
/// cities to the same few, so equal ones are chosen in an order that looks random. It is the same on
/// every run.
pub(crate) struct CheapestArcs {
    pub(crate) out_of: ArcsByCity,
    pub(crate) into: ArcsByCity,
}

impl CheapestArcs {
    /// `count` arcs in each direction, or all of them if there are fewer.
    pub(crate) fn new<const SYMMETRIC: bool>(
        costs: &Matrix<SYMMETRIC>,
        leaving: &[f64],
        entering: &[f64],
        count: usize,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        let cities = costs.cities;
        let count = count.min(cities - 1);
        let mut out_of = vec![Vec::with_capacity(count); cities];
        let mut into = vec![Vec::with_capacity(count); cities];
        // The dearest arc kept so far into each city, once there are enough. Most arcs only need to
        // be compared with this and with the dearest one out of the city.
        let mut limits = vec![f64::INFINITY; cities];
        for (from, row) in costs.costs.chunks_exact(cities).enumerate() {
            check_stop(stop)?;
            let mut limit = f64::INFINITY;
            for (to, cost) in row.iter().enumerate() {
                let priced = cost + (leaving[from] + entering[to]);
                if to == from || (priced > limit && priced > limits[to]) {
                    continue;
                }
                keep(&mut out_of[from], count, &mut limit, (priced, to), from);
                keep(&mut into[to], count, &mut limits[to], (priced, from), to);
            }
        }
        Ok(Self { out_of, into })
    }

    /// What each arc costs with prices, and the city it leaves and the one it enters. Those that are
    /// among the cheapest of both appear twice.
    pub(crate) fn arcs(&self) -> impl Iterator<Item = (f64, [u32; 2])> {
        let by_city = self.out_of.iter().zip(&self.into).zip(0..);
        by_city.flat_map(|((out_of, into), city)| {
            let out_of = out_of.iter().map(move |&(cost, to)| (cost, [city, to]));
            let into = into.iter().map(move |&(cost, from)| (cost, [from, city]));
            out_of.chain(into)
        })
    }
}

/// Puts an arc of `city` where it belongs among the kept ones, unless it is too dear.
fn keep(
    kept: &mut Vec<(f64, u32)>,
    count: usize,
    limit: &mut f64,
    (priced, other): (f64, usize),
    city: usize,
) {
    if priced > *limit {
        return;
    }
    let tie_break = scrambled(city, other);
    let place = kept.partition_point(|&(kept, before)| {
        kept < priced || (kept == priced && scrambled(city, before as usize) < tie_break)
    });
    if place == count {
        return;
    }
    kept.truncate(count - 1);
    kept.insert(place, (priced, other as u32));
    if kept.len() == count {
        *limit = kept[count - 1].0;
    }
}

/// Different for every `other`, and in no visible order.
fn scrambled(city: usize, other: usize) -> u64 {
    let pair = ((city as u64) << 32) | other as u64;
    let mixed = pair.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29);
    mixed.wrapping_mul(0xBF58_476D_1CE4_E5B9)
}
