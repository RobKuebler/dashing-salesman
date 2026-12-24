use std::collections::HashSet;
use std::fs::{read_dir, read_to_string};
use std::thread;

/// The number of physical cores this program may use, as far as the system tells.
///
/// shortcut: only Linux tells which logical cores share a physical one, so Windows and Macs with
/// Intel processors get twice as many threads as cores. The `num_cpus` crate knows more.
pub(crate) fn physical_cores() -> usize {
    // This respects the limits of containers.
    let logical = thread::available_parallelism().map_or(1, |count| count.get());
    let entries = read_dir("/sys/devices/system/cpu").into_iter().flatten();
    // Every logical core lists all that are on the same physical one.
    let physical: HashSet<_> = entries
        .filter_map(|cpu| {
            read_to_string(cpu.ok()?.path().join("topology/thread_siblings_list")).ok()
        })
        .collect();
    if physical.is_empty() {
        return logical;
    }
    logical.min(physical.len())
}
