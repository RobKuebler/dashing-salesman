use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use dashing_salesman::dummy;

#[test]
fn lists_the_positions_of_the_values_from_smallest_to_largest() {
    let stop = AtomicBool::new(false);
    let positions = dummy(&[2.5, -1.0, 7.0, 0.0], Duration::ZERO, &stop);
    assert_eq!(positions, Some(vec![1, 3, 0, 2]));
}

#[test]
fn works_for_the_whole_duration() {
    let start = Instant::now();
    dummy(&[1.0], Duration::from_millis(100), &AtomicBool::new(false));
    assert!(start.elapsed() >= Duration::from_millis(100));
}

#[test]
fn returns_nothing_once_told_to_stop() {
    let start = Instant::now();
    let positions = dummy(&[1.0], Duration::from_secs(30), &AtomicBool::new(true));
    assert_eq!(positions, None);
    assert!(start.elapsed() < Duration::from_secs(1));
}
