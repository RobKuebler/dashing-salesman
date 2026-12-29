//! Copies the library's crossover.rs without its `//!` lines, which `include!` does not allow. Included in a module of
//! our own, its private parts are open to `src/crossover/spread.rs`, and the library stays unchanged.
use std::{env, fs, path::Path};

fn main() {
    let source = "../../../dashing-salesman/src/crossover.rs";
    println!("cargo::rerun-if-changed={source}");
    let text = fs::read_to_string(source).unwrap();
    let lines: Vec<_> = text
        .lines()
        .filter(|line| !line.starts_with("//!"))
        .collect();
    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("crossover.rs"),
        lines.join("\n"),
    )
    .unwrap();
}
