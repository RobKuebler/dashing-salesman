# Packaging Rust for Python

Type: research
Status: resolved
Blocked by: none
Map: ../map.md

## Question

How should the Rust solver be shipped as a pip-installable package?

- Current PyO3 and maturin: supported Python versions including 3.15, abi3 and free-threaded builds.
- Zero-copy NumPy input, releasing the GIL during a solve, Ctrl-C handling.
- Portable wheels versus `target-cpu=native`; runtime CPU feature detection. Benchmarks should use the build users install.
- Building and publishing wheels for Linux, macOS and Windows.

## Answer

Full findings with sources: branch `research/packaging`, read with `git show research/packaging:docs/research/packaging.md`. From docs, source and release metadata; nothing was compiled.

- PyO3 0.30.1, rust-numpy 0.30.0, maturin >= 1.16; a pure-Rust core crate plus a thin binding crate; minimum Rust 1.85.
- Two wheels per platform plus a source distribution: `cp311-abi3` and `cp315-abi3.abi3t` (3.15+, including free-threaded). Start with Linux x86-64 and ARM64, macOS ARM64, Windows x86-64.
- Copy coordinates. Matrices can be borrowed if row-major; other layouts must be copied. Do not trust `as_slice()` alone: it accepts column-major arrays and would silently transpose an asymmetric matrix.
- Ctrl-C: solve on a worker thread with a stop flag while the calling thread waits with the GIL released and checks signals. Works only when called from Python's main thread.
- Never publish `target-cpu=native` wheels. Baseline build; add AVX2 dispatch once at solve entry only if a prototype shows a gain. Dispatch must sit above the tour interface.
- Benchmark the release wheel, installed in a clean environment. Publish from GitHub Actions with PyPI trusted publishing.

Unverified, test first when building: rust-numpy with plain `abi3` (the wheel plan depends on it), Ctrl-C behaviour, borrowing across a released GIL, speed cost of `abi3`, older pip versions accepting `abi3t` wheels.

Superseded in part by ticket 10: matrices are always copied, never borrowed.
