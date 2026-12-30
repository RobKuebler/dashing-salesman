//! Several threads for one tour or path: each searches its own piece of it, as a path between the
//! ends of the piece. So the pieces always join back into one.

use std::panic::resume_unwind;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use crate::candidates::Candidates;
use crate::costs::{Costs, Priced};
use crate::error::Error;
use crate::path::Path;
use crate::random::Random;
use crate::search::{Cooling, Search};
use crate::watch::Watch;

/// How often the tour gets cut, each time at new places.
const ROUNDS: usize = 5;
/// At the end of each round, one thread searches the whole tour for this share of the round.
/// Without it, clustered instances end worse than on one thread, because route kicks can only
/// reconnect long edges of the same piece.
const WHOLE_TOUR_SHARE: f64 = 0.25;

/// Goes on from the locally optimal round trip `order` until the time is up. There must be at least
/// 10 cities per thread, because each needs 8 candidates in its piece. For the round trip behind a
/// path it takes 20, because the first and last piece can be half as long as the others.
///
/// A fixed number of kicks stands for the time, as it does everywhere. So every thread makes as
/// many kicks as one thread alone would make in the same step.
pub(crate) fn search_in_pieces<C: Costs>(
    costs: &Priced<C>,
    candidates: &Candidates,
    mut order: Vec<usize>,
    threads: usize,
    cooling: Cooling,
    watch: &mut Watch,
    random: &mut Random,
) -> Result<Vec<usize>, Error> {
    let mut kicks = 0;
    // A step may end with a worse tour than it began with, because kicks may make it worse for a
    // while. If the time runs out then, this one counts.
    let mut best = (cost_of(costs, &order), order.clone());
    for round in 0..ROUNDS {
        for (whole, end) in [(false, 1.0 - WHOLE_TOUR_SHARE), (true, 1.0)] {
            // The share of the time that is left after this step.
            let until = 1.0 - (round as f64 + end) / ROUNDS as f64;
            watch.look()?;
            if watch.share_left(cooling.began, kicks) <= until {
                continue;
            }
            if whole {
                let mut search = Search::new(costs, candidates, order);
                search.skip_local_search();
                kicks = search.run(cooling, kicks, |left| left <= until, watch, random)?;
                order = search.order();
            } else {
                let first = first_place(costs, &order, random);
                order.rotate_left(first);
                (order, kicks) = improve_pieces(
                    costs, candidates, &order, threads, cooling, kicks, until, watch, random,
                )?;
            }
            let cost = cost_of(costs, &order);
            if cost <= best.0 {
                best = (cost, order.clone());
            }
        }
    }
    Ok(best.1)
}

/// The place in a round trip where the first piece begins. For a path, this is one of its ends, so
/// that no piece contains the dummy city or the locked edge. Otherwise it is random.
fn first_place<C: Costs>(costs: &C, order: &[usize], random: &mut Random) -> usize {
    let place = |city| {
        let place = order.iter().position(|&other| other == city);
        place.expect("an order visits every city")
    };
    if let Some(dummy) = costs.dummy_city() {
        return place(dummy) + 1;
    }
    let Some([one, other]) = costs.locked_edge() else {
        return random.below(order.len());
    };
    let first = place(one);
    let next = (first + 1) % order.len();
    if order[next] == other { next } else { first }
}

/// What a round trip costs without prices and the locked edge.
pub(crate) fn cost_of<C: Costs>(costs: &C, order: &[usize]) -> f64 {
    let next = order.iter().cycle().skip(1);
    let edges = order.iter().zip(next);
    let edges = edges.filter(|&(&a, &b)| !costs.is_locked(a, b));
    edges.map(|(&a, &b)| costs.cost_without_prices(a, b)).sum()
}

/// Cuts `order` into one piece per thread, the first one beginning at its first city. Then every
/// thread searches its piece until only the share `until` of the time is left. Returns the new order,
/// in which every piece still has its place and its ends, and how many kicks there were so far.
///
/// The round trip behind a path must begin at one of its ends, with the dummy city as the last one.
/// Its first cut cannot move, so all others are shifted at random.
#[expect(clippy::too_many_arguments)]
pub(crate) fn improve_pieces<C: Costs>(
    costs: &Priced<C>,
    candidates: &Candidates,
    order: &[usize],
    threads: usize,
    cooling: Cooling,
    kicks: u64,
    until: f64,
    watch: &Watch,
    random: &mut Random,
) -> Result<(Vec<usize>, u64), Error> {
    let cities = costs.real_cities();
    let mut cuts: Vec<_> = (0..=threads)
        .map(|piece| piece * cities / threads)
        .collect();
    if costs.dummy_city().is_some() || costs.locked_edge().is_some() {
        // By up to half a piece in either direction. So apart from the first and last half piece,
        // every edge is as likely to be cut as in a round trip.
        let length = cities / threads;
        let shift = random.below(length);
        for cut in &mut cuts[1..threads] {
            *cut = *cut + shift - length / 2;
        }
    }
    let pieces = &Pieces::new(&order[..cities], cuts);
    let cost = cost_of(costs, order);
    let abandoned = &AtomicBool::new(false);
    let search = |piece: usize, mut random: Random| {
        let _guard = AbandonOnPanic(abandoned);
        let cities = &pieces.cities[piece];
        let start: Vec<_> = (pieces.order(piece).iter())
            .map(|&city| pieces.places[city][1] as usize)
            .collect();
        let (first, last) = (start[0], start[start.len() - 1]);
        let (part, prices) = costs.part(cities);
        let priced = &Priced::new(&part, prices);
        let path = &Path::between(priced, first, last);
        let number = |city: u32| {
            // The dummy city is in no piece.
            let &[owner, number] = pieces.places.get(city as usize)?;
            (owner as usize == piece).then_some(number as usize)
        };
        let candidates = &candidates.within(path, cities, number, &start);
        let mut search = Search::new(path, candidates, start);
        search.skip_local_search();
        search.belongs_to(cost, order.len());
        let watch = &mut Watch::new(watch.limit, watch.stop);
        let done = |left| left <= until || abandoned.load(Ordering::Relaxed);
        let kicks = search.run(cooling, kicks, done, watch, &mut random)?;
        let found = path.open(search.order()).into_iter();
        Ok((found.map(|city| cities[city] as usize).collect(), kicks))
    };
    let search = &search;
    thread::scope(|scope| {
        let threads: Vec<_> = (0..threads)
            .map(|piece| {
                // Not from inside the thread, so that the order in which they run does not matter.
                let random = Random(random.next());
                // If the system has no thread left, the piece stays as it is.
                let thread = thread::Builder::new();
                thread
                    .spawn_scoped(scope, move || search(piece, random))
                    .ok()
            })
            .collect();
        let mut joined = Vec::with_capacity(order.len());
        let mut made = kicks;
        for (piece, thread) in threads.into_iter().enumerate() {
            let Some(thread) = thread else {
                joined.extend(pieces.order(piece));
                continue;
            };
            let result = thread.join().unwrap_or_else(|panic| resume_unwind(panic));
            let (found, kicks): (Vec<_>, _) = result?;
            joined.extend(found);
            made = kicks;
        }
        joined.extend(costs.dummy_city());
        Ok((joined, made))
    })
}

/// Tells the other threads to end when this one panics. Otherwise the call would only end when
/// their time is up.
pub(crate) struct AbandonOnPanic<'a>(pub(crate) &'a AtomicBool);

impl Drop for AbandonOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.store(true, Ordering::Relaxed);
        }
    }
}

/// The real cities of a round trip, cut into pieces. Every piece numbers its cities from 0.
struct Pieces<'a> {
    order: &'a [usize],
    /// Where each piece begins, and where the last one ends.
    cuts: Vec<usize>,
    /// The piece that each city is in, and its number there.
    places: Vec<[u32; 2]>,
    /// The cities of each piece. They keep the order they have in the instance, where cities with
    /// similar numbers lie close together.
    cities: Vec<Vec<u32>>,
}

impl<'a> Pieces<'a> {
    fn new(order: &'a [usize], cuts: Vec<usize>) -> Self {
        let count = cuts.len() - 1;
        let mut pieces = Self {
            order,
            cuts,
            places: vec![[0; 2]; order.len()],
            cities: vec![Vec::new(); count],
        };
        for piece in 0..count {
            for &city in pieces.order(piece) {
                pieces.places[city][0] = piece as u32;
            }
        }
        for (city, [piece, number]) in (0..).zip(&mut pieces.places) {
            let cities = &mut pieces.cities[*piece as usize];
            *number = cities.len() as u32;
            cities.push(city);
        }
        pieces
    }

    /// The cities of a piece as the tour visits them, with their numbers in the instance.
    fn order(&self, piece: usize) -> &'a [usize] {
        &self.order[self.cuts[piece]..self.cuts[piece + 1]]
    }
}
