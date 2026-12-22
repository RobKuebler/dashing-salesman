# Packaging Rust for Python

Type: research
Status: claimed
Blocked by: none
Map: ../map.md

## Question

How should the Rust solver be shipped as a pip-installable package?

- Current PyO3 and maturin: supported Python versions including 3.15, abi3 and free-threaded builds.
- Zero-copy NumPy input, releasing the GIL during a solve, Ctrl-C handling.
- Portable wheels versus `target-cpu=native`; runtime CPU feature detection. Benchmarks should use the build users install.
- Building and publishing wheels for Linux, macOS and Windows.
