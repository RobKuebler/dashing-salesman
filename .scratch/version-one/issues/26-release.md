# 26: Release version one

**Spec:** [sections 2 and 11](../../tsp-solver/spec.md). Reasons: design tickets [04](../../tsp-solver/issues/04-packaging.md) and [23](../../tsp-solver/issues/23-package-name.md).

**What to build:** `pip install dashing-salesman` and `cargo add dashing-salesman` give users version one. This needs a human for the PyPI and crates.io accounts and for the final decision to publish. An agent can prepare everything else.

**Blocked by:** 24, 25

**Status:** ready-for-human

- [ ] The long version of the tests, with many more instances, passes.
- [ ] The Python tests pass against the finished wheels on all four platforms, with both wheels each.
- [ ] The full release gate passes with the final wheel, not an earlier build: coordinates, asymmetric, several cores, exact solve and lower bound.
- [ ] The published benchmark numbers match that run.
- [ ] Trusted publishing from GitHub Actions is set up on PyPI, and `dashing-salesman-python` cannot be published to crates.io.
- [ ] The user has approved publishing. A published version cannot be replaced, only withdrawn.
- [ ] After publishing, a clean install from PyPI and from crates.io solves a small example.
- [ ] The released wheel is kept as the comparison version for the quick benchmark.
