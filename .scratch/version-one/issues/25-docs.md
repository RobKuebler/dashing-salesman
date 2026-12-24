# 25: Docs

**Spec:** [section 12](../../tsp-solver/spec.md), and [section 15](../../tsp-solver/spec.md) for known limits.

**What to build:** A new user can install the package, solve a first instance, choose between coordinates and a matrix, and know what to expect of every method, all from the README and the docstrings.

**Blocked by:** 04, 05, 12, 14, 20, 23

**Status:** ready-for-agent

- [ ] Every point in section 12 is covered.
- [ ] Every public method has a docstring in Python and in Rust, with its arguments, result and errors.
- [ ] The benchmark numbers are the ones measured in tickets 12, 14, 15, 20 and 23, not the prototype's. It is stated plainly where rivals are better.
- [ ] The statement about cores matches what ticket 14 decided for paths.
- [ ] Rough times by size for the named heuristics are measured, not estimated.
- [ ] Every code example is run by a test.
- [ ] The words are used as defined in the glossary.
- [ ] Both licence files are there, and the package pages on PyPI and crates.io will show the README.
