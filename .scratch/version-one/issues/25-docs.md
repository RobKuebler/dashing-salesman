# 25: Docs

**Spec:** [section 12](../../tsp-solver/spec.md), and [section 15](../../tsp-solver/spec.md) for known limits.

**What to build:** A new user can install the package, solve a first instance, choose between coordinates and a matrix, and know what to expect of every method, all from the README and the docstrings.

**Blocked by:** 04, 05, 12, 14, 20, 23

**Status:** ready-for-agent

- [ ] Every point in section 12 is covered.
- [x] Every public method has a docstring in Python and in Rust, with its arguments, result and errors.
- [x] The benchmark numbers are the ones measured in tickets 12, 14, 15, 20 and 23, not the prototype's. It is stated plainly where rivals are better.
- [x] The statement about cores matches what ticket 14 decided for paths.
- [x] Rough times by size for the named heuristics are measured, not estimated.
- [x] Every code example is run by a test.
- [x] The words are used as defined in the glossary.
- [x] Both licence files are there, and the package pages on PyPI and crates.io will show the README.

## Comments

**2026-12-24, written without the numbers that need measuring.** `README.md` is new, and both `pyproject.toml` and `dashing-salesman/Cargo.toml` name it. `tests/test_docs.py` runs the README's Python examples and the Python docstring examples, and checks that the README's Rust example is the crate example, which `cargo test --doc` runs.

The README and docstrings describe the finished version one.

**What is missing.** Each place in the README has a marker: `grep -n "TODO" README.md`.

| Number or statement | From ticket |
|---|---|
| Setup time and peak memory of `solve` with a matrix of 10,000 cities | 18 |
| Coordinates: how close `solve` comes to the best known tours, against linkern and fast-tsp | 12 |
| pla85900 against linkern at 10 and 60 s | 12 |
| xmc10150 against fast-tsp at 1, 10 and 60 s | 12 |
| Asymmetric: how close `solve` comes to the optimum at 1 and 10 s | 20 |
| Exact solve: sizes usually proven within 10 s, and the exceptions (the spec's "150, 80, often 100" and pr76, p43 are the prototype's) | 23 |
| Whether paths gain from several cores, or use one after all | 14 |
| Whether clustered asymmetric matrices can still end far too long (not a number) | 27 |
| `lower_bound` time and memory with a matrix of 10,000 cities | 16 |
| Whether matrices with random costs still stay far above the bound | none yet (marked `TODO no ticket yet`) |
| `lower_bound`: how much longer for clusters far apart | 15 (open point in its comments) |

In the sources, which have no markers, these may need the same update: `solve`'s docstring on threads (only if ticket 14 switches paths off again, Rust and Python), and `lower_bound`'s docstrings on matrices (ticket 16) and on clusters far apart (ticket 15). What the README says about rivals and random costs rests on prototype tests until ticket 12, and for random costs a ticket still to be named, check it.

**The other open boxes:** "Every point in section 12" and "benchmark numbers" wait for the numbers above. The statement about cores says what is built, but ticket 14 has not measured yet whether paths keep several cores. Rough times for the named heuristics come from tickets 04, 05 and 06: coordinates only, and not every size.

**2026-12-24, after merging tickets 14, 19 and 22.** Paths use several cores, asymmetric paths and the exact solve for every kind work, so nothing in the README or the docstrings describes something that is missing. Section 12 is covered apart from the numbers above.

**Packages, checked without uploading.** `cargo package --no-verify` puts the README and both licence files into the crate, identical to those in the root. The source distribution and a debug wheel hold them too, the README as the long description, and `twine check --strict` passes on both. The README has no relative links or images. How the pages look is seen for certain only after the upload in ticket 26.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). One point of section 12 is open: "up to about 10 s of setup at 10,000 cities" for matrices. Setup alone was not measured, so the README does not claim it. The README now has the numbers of this night and no `TODO` for a ticket. One is left for the matrices with random costs, which has no ticket. The gates of tickets [12](12-pass-coordinates-gate.md) and [20](20-pass-asymmetric-gate.md) do not pass yet: if tuning changes the solver, the numbers have to be measured again.

**2026-12-26, finished for the release** (the user asked to stop all test and benchmark runs). README figures are those of the newest reports (committed in `f02c13c`); the `TODO` on random costs is now a statement about the prototype. The exact gate was rerun on a wheel from `5b26146` and stopped after 155 of its runs, with other work on the machine: all 10 s runs prove the same instances as the [evening run of 2026-12-25](../results/2026-12-25-evening-gate-exact.md), so the README's exact figures stand. Of the 60 s goals, kroB150, dc112 and dc134 were not proven this time; the README claims nothing about them.

**Open:** setup time of `solve` with a matrix of 10,000 cities is still not measured alone, so the README only states the 10.5 s of a 10 s budget, and the first box stays unchecked. Matrices with random costs were not measured. The docs tests and the two-axis code review were not run after the last edits.
