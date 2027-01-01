//! Shares the work on a whole matrix among threads. Results do not depend on how many there are.

use std::ops::Range;
use std::sync::atomic::AtomicBool;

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
