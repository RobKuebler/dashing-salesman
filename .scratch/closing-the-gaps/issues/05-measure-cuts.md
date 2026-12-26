# 05: Measure what cuts would bring

**Spec:** [spec.md](../spec.md). Reasons: [research on Concorde](../research.md#concorde).

**Question:** How much of the gap at the root would cuts close on the instances that are hard for us?

**What to build:** A throwaway script outside the library, about 200 lines of Python with `highspy`. It reads the edges left after our root, solves the linear program with subtour constraints, then adds blossoms, then simple combs, and reports the bound after each step.

**Blocked by:** none. Comes after tickets 01 to 03.

**Status:** ready-for-agent

- [ ] `highspy` goes into the benchmark environment only. It is not a dependency of the library.
- [ ] **Self-check:** with subtour constraints alone, the bound equals our root bound up to rounding.
- [ ] Measured on pr76, pr136, kroB150, kroA200 and two generated instances with 200 cities.
- [ ] **Result:**
  - kroA200's gap falls from 1.04% to 0.3% or less with blossoms alone: suggest cuts inside our 1-tree, without an LP solver.
  - Only combs get it there: suggest a small solver with cuts on microlp or HiGHS, and ask the user about the dependency.
  - It stays above 0.3%: cuts are dropped.

## Comments

**2026-12-26, opened.** The user accepts an LP solver in principle, but decides only with these numbers. Not covered: how fast a real solver with cuts would be, and asymmetric instances.
