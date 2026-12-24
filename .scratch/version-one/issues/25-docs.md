# 25: Docs

**Spec:** [section 12](../../tsp-solver/spec.md), and [section 15](../../tsp-solver/spec.md) for known limits.

**What to build:** A new user can install the package, solve a first instance, choose between coordinates and a matrix, and know what to expect of every method, all from the README and the docstrings.

**Blocked by:** 04, 05, 12, 14, 20, 23

**Status:** ready-for-agent

- [ ] Every point in section 12 is covered.
- [x] Every public method has a docstring in Python and in Rust, with its arguments, result and errors.
- [ ] The benchmark numbers are the ones measured in tickets 12, 14, 15, 20 and 23, not the prototype's. It is stated plainly where rivals are better.
- [ ] The statement about cores matches what ticket 14 decided for paths.
- [ ] Rough times by size for the named heuristics are measured, not estimated.
- [x] Every code example is run by a test.
- [x] The words are used as defined in the glossary.
- [ ] Both licence files are there, and the package pages on PyPI and crates.io will show the README.

## Comments

**2026-12-24, written without the numbers that need measuring.** `README.md` is new, and both `pyproject.toml` and `dashing-salesman/Cargo.toml` name it. `tests/test_docs.py` runs the README's Python examples and the Python docstring examples, and checks that the README's Rust example is the crate example, which `cargo test --doc` runs.

The README and docstrings describe the finished version one. Until tickets 19 and 22 are merged, asymmetric paths above 14 cities and `solve_exact` on asymmetric instances and paths still raise errors. No example needs them.

**What is missing.** Each place in the README has a marker: `grep -n "TODO" README.md`.

| Number or statement | From ticket |
|---|---|
| Setup time and peak memory of `solve` with a matrix of 10,000 cities | 18 |
| Coordinates: how close `solve` comes to the best known tours, against linkern and fast-tsp | 12 |
| pla85900 against linkern at 10 and 60 s | 12 |
| xmc10150 against fast-tsp at 1, 10 and 60 s | 12 |
| Asymmetric: how close `solve` comes to the optimum at 1 and 10 s | 20 |
| Exact solve: sizes usually proven within 10 s, and the exceptions (the spec's "150, 80, often 100" and pr76, p43 are the prototype's) | 23 |
| Whether paths use several cores | 14 |
| `lower_bound` time and memory with a matrix of 10,000 cities | 16 |
| Whether matrices with random costs still stay far above the bound | none yet (marked `TODO no ticket yet`) |
| `lower_bound`: how much longer for clusters far apart | 15 (open point in its comments) |

In the sources, which have no markers, these need the same update: `solve`'s docstring on threads for paths (ticket 14, Rust and Python), and `lower_bound`'s docstrings on matrices (ticket 16) and on clusters far apart (ticket 15). What the README says about rivals and random costs rests on prototype tests until ticket 12, and for random costs a ticket still to be named, check it.

**The other open boxes:** "Every point in section 12", "benchmark numbers" and the statement about cores wait for the numbers above. The package pages need `cargo package` and the PyPI upload of ticket 26 to be seen. Rough times for the named heuristics come from tickets 04, 05 and 06: coordinates only, and not every size.
