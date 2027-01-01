//! Shares the work on a whole matrix among threads. Results do not depend on how many there are.

use std::ops::Range;
use std::sync::atomic::AtomicBool;
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::crossover::share_out;
use crate::error::{Error, check_stop};

/// How many rows a thread takes at a time. Smaller matrices are done before another thread has started.
const BLOCK: usize = 256;

/// Calls `work` for all rows, in blocks. Each of the threads has a state of its own, which begins as `state`.
/// Returns the results of the blocks in order, and the states.
pub(crate) fn for_rows<S: Clone + Send, T: Send>(
    rows: usize,
    threads: usize,
    stop: &AtomicBool,
    state: S,
    work: impl Fn(&mut S, Range<usize>) -> T + Sync,
) -> Result<(Vec<T>, Vec<S>), Error> {
    let blocks = rows.div_ceil(BLOCK);
    let mut states = vec![state; threads.min(blocks).max(1)];
    let done = share_out(&mut states, blocks, |state, block| {
        check_stop(stop)?;
        let first = block * BLOCK;
        Ok(Some(work(state, first..rows.min(first + BLOCK))))
    })?;
    Ok((done.into_iter().map(|(_, result)| result).collect(), states))
}

/// Calls `work` with the number of each row and the row itself.
pub(crate) fn change_rows(
    matrix: &mut [f64],
    cities: usize,
    threads: usize,
    stop: &AtomicBool,
    work: impl Fn(usize, &mut [f64]) + Sync,
) -> Result<(), Error> {
    let blocks: Vec<_> = matrix.chunks_mut(BLOCK * cities).map(Mutex::new).collect();
    for_rows(cities, threads, stop, (), |(), rows| {
        let mut block = lock(&blocks[rows.start / BLOCK]);
        for (row, costs) in rows.zip(block.chunks_exact_mut(cities)) {
            work(row, costs);
        }
    })?;
    Ok(())
}

/// Replaces the costs from `a` to `b` and from `b` to `a` for all `a` below `b`.
pub(crate) fn change_pairs(
    matrix: &mut [f64],
    cities: usize,
    threads: usize,
    stop: &AtomicBool,
    new: impl Fn(f64, f64) -> [f64; 2] + Sync,
) -> Result<(), Error> {
    /// Goes through the matrix in tiles of this size, because reading whole columns is slow.
    const TILE: usize = 64;
    let blocks: Vec<_> = matrix.chunks_mut(BLOCK * cities).map(Mutex::new).collect();
    // Neighbours in this order rarely need the same block, so threads rarely wait for each other.
    let pairs: Vec<_> = (0..blocks.len())
        .flat_map(|apart| (apart..blocks.len()).map(move |second| (second - apart, second)))
        .collect();
    let tiles = |block: usize| (block * BLOCK..cities.min((block + 1) * BLOCK)).step_by(TILE);
    let mut workers = vec![(); threads.min(pairs.len()).max(1)];
    share_out(&mut workers, pairs.len(), |(), pair| {
        check_stop(stop)?;
        let (first, second) = pairs[pair];
        // Always the lower one first, so that no two threads wait for each other.
        let upper = &mut lock(&blocks[first]);
        let mut lower = (first != second).then(|| lock(&blocks[second]));
        for rows in tiles(first) {
            for columns in tiles(second).filter(|&columns| columns >= rows) {
                for a in rows..cities.min(rows + TILE) {
                    for b in columns.max(a + 1)..cities.min(columns + TILE) {
                        let there = (a - first * BLOCK) * cities + b;
                        let back = (b - second * BLOCK) * cities + a;
                        let old = lower.as_ref().map_or(upper[back], |lower| lower[back]);
                        let [new_there, new_back] = new(upper[there], old);
                        upper[there] = new_there;
                        match &mut lower {
                            Some(lower) => lower[back] = new_back,
                            None => upper[back] = new_back,
                        }
                    }
                }
            }
        }
        Ok(Some(()))
    })?;
    Ok(())
}

/// A thread that panicked ends the whole search anyway.
fn lock<T>(block: &Mutex<T>) -> MutexGuard<'_, T> {
    block.lock().unwrap_or_else(PoisonError::into_inner)
}
