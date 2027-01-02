use std::ops::Range;
use std::sync::atomic::AtomicBool;

use crate::costs::{AT_ONCE, Rows, in_groups};
use crate::error::Error;
use crate::rows::for_rows;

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
                    let mut keep_cheap =
                        |tos: Range<usize>, limits: &mut [f64], limit: &mut f64| {
                            for to in tos.filter(|&to| to != from) {
                                let priced = row[to] + (leaving[from] + entering[to]);
                                keep(&mut out_of, count, limit, (priced, to), from);
                                keep(&mut into[to], count, &mut limits[to], (priced, from), to);
                            }
                        };
                    let (groups, rest) = in_groups(row);
                    for ((costs, entering), first) in groups
                        .zip(in_groups(entering).0)
                        .zip((0..).step_by(AT_ONCE))
                    {
                        let group = first..first + AT_ONCE;
                        let limits_into: &[f64; AT_ONCE] =
                            limits[group.clone()].try_into().expect("it has this size");
                        // Nearly always all of them are too dear. Counting them needs no branches, so it is quick to
                        // see. If the largest possible costs have led to numbers that compare with nothing, they do
                        // not count.
                        let mut too_dear = 0;
                        for i in 0..AT_ONCE {
                            let priced = costs[i] + (leaving[from] + entering[i]);
                            too_dear += u64::from((priced > limit) & (priced > limits_into[i]));
                        }
                        if too_dear < AT_ONCE as u64 {
                            keep_cheap(group, limits, &mut limit);
                        }
                    }
                    keep_cheap(cities - rest.len()..cities, limits, &mut limit);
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
