//! A fast traveling salesman solver.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Stands in for a solve until there is one: works for `duration`, then
/// returns the positions of `values` from smallest to largest.
///
/// Returns `None` if `stop` becomes true before that.
pub fn dummy(values: &[f64], duration: Duration, stop: &AtomicBool) -> Option<Vec<usize>> {
    let start = Instant::now();
    while start.elapsed() < duration {
        if stop.load(Ordering::Relaxed) {
            return None;
        }
        std::hint::spin_loop();
    }
    let mut positions: Vec<usize> = (0..values.len()).collect();
    positions.sort_by(|&a, &b| values[a].total_cmp(&values[b]));
    Some(positions)
}
