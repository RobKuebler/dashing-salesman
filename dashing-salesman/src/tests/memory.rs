//! Measures how much memory a test needs, apart from what other tests need at the same time.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

#[global_allocator]
static COUNTING: Counting = Counting;

thread_local! {
    /// How many bytes this thread holds, and the most it has held.
    static HELD: Cell<[isize; 2]> = const { Cell::new([0; 2]) };
}

fn count(bytes: isize) {
    let [held, most] = HELD.get();
    HELD.set([held + bytes, most.max(held + bytes)]);
}

/// SAFETY: all of it is up to the allocator of the system.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size() as isize);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, memory: *mut u8, layout: Layout) {
        count(-(layout.size() as isize));
        unsafe { System.dealloc(memory, layout) }
    }
}

/// The most bytes that `work` holds at once, if it only uses this thread.
pub(super) fn most_held(work: impl FnOnce()) -> isize {
    let [before, _] = HELD.get();
    HELD.set([before; 2]);
    work();
    HELD.get()[1] - before
}
