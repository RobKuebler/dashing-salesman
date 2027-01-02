use std::sync::atomic::AtomicBool;

use crate::costs::Rows;
use crate::error::Error;
use crate::rows::for_rows;

/// How many arcs are compared at once.
const AT_ONCE: usize = 8;

/// A few arcs of each city, as their cost with prices and the city at the other end. The cheapest
/// comes first.
type ArcsByCity = Vec<Vec<(f64, u32)>>;

/// The cheapest arcs of each city in a matrix.
///
/// Many arcs can cost the same. Always taking those with the lowest city numbers would send all
/// cities to the same few, so equal ones are chosen in an order that looks random. It is the same on
/// every run.
#[derive(Clone)]
pub(crate) struct CheapestArcs {
    pub(crate) out_of: ArcsByCity,
    pub(crate) into: ArcsByCity,
}

impl CheapestArcs {
    /// `count` arcs in each direction, or all of them if there are fewer.
    pub(crate) fn new<C: Rows>(
        costs: &C,
        leaving: &[f64],
        entering: &[f64],
        count: usize,
        threads: usize,
        stop: &AtomicBool,
    ) -> Result<Self, Error> {
        let cities = costs.cities();
        let count = count.min(cities - 1);
        // Each thread has its own arcs into the cities, and the dearest one kept so far into each, once
        // there are enough. Most arcs only need to be compared with this and with the dearest one out of
        // the city.
        let none = (
            vec![Vec::new(); cities],
            vec![f64::INFINITY; cities],
            Vec::new(),
        );
        let (out_of, parts) = for_rows(
            cities,
            threads,
            stop,
            none,
            |(into, limits, space), rows| {
                let arcs_out_of = |from: usize| {
                    let mut out_of = Vec::with_capacity(count);
                    let mut limit = f64::INFINITY;
                    let row = costs.row(from, space);
                    for first in (0..cities).step_by(AT_ONCE) {
                        let some = first..cities.min(first + AT_ONCE);
                        let arcs = row[some.clone()].iter().zip(&entering[some.clone()]);
                        // Nearly always none of them is cheap enough. Without branches, that is quick to see.
                        let cheap = arcs.zip(&limits[some.clone()]).fold(false, |any, arc| {
                            let ((cost, entering), limit_into) = arc;
                            let priced = cost + (leaving[from] + entering);
                            // Also true if the largest possible costs have led to numbers that compare with nothing.
                            any | !((priced > limit) & (priced > *limit_into))
                        });
                        if !cheap {
                            continue;
                        }
                        for to in some.filter(|&to| to != from) {
                            let priced = row[to] + (leaving[from] + entering[to]);
                            keep(&mut out_of, count, &mut limit, (priced, to), from);
                            keep(&mut into[to], count, &mut limits[to], (priced, from), to);
                        }
                    }
                    out_of
                };
                rows.map(arcs_out_of).collect::<Vec<_>>()
            },
        )?;
        let out_of = out_of.into_iter().flatten().collect();
        let mut parts = parts.into_iter();
        let (mut into, mut limits, _) = parts.next().expect("there is at least one thread");
        for (part, ..) in parts {
            for (to, arcs) in part.into_iter().enumerate() {
                for (priced, from) in arcs {
                    let arc = (priced, from as usize);
                    keep(&mut into[to], count, &mut limits[to], arc, to);
                }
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
