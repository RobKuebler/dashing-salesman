# 21: Exact solve for symmetric round trips

**Spec:** [section 8](../../tsp-solver/spec.md). Reasons: design tickets [05](../../tsp-solver/issues/05-distances.md), [08](../../tsp-solver/issues/08-exact-solve.md) and [16](../../tsp-solver/issues/16-exact-speed.md).

**What to build:** `solve_exact` finds a round trip on a symmetric instance and proves it optimal. If the budget runs out first, it returns the best tour, a lower bound and the gap. Write the branch and bound so that ticket 22 can add asymmetric instances and paths to the same code.

**Blocked by:** 16

**Status:** ready-for-agent

- [ ] The result has `order`, `cost`, `lower_bound`, `gap_percent` and `proven_optimal`, with the gap rules in section 3 for a bound of 0.
- [ ] The solve follows section 8: heuristic start, root with a check of all pairs, patient ascent on the short list, excluding and requiring edges, branching by trial, and restarts.
- [ ] Coordinates never become a matrix. The root uses the k-d tree check, a combination the prototypes never tried.
- [ ] Both meanings of proven optimal work, and the solver detects which one applies. The rounding margin is subtracted from every bound.
- [ ] `time_budget=None` runs until the proof, or stops after the root if too many edges remain. Memory stays below 1.5 GB.
- [ ] The root reserves time for one check of all pairs, so a short budget still gives a valid lower bound.
- [ ] Tests compare with dynamic programming, and half of the cases start from a deliberately bad tour. No proof is wrong and no bound is above the optimum.
- [ ] Asymmetric instances and paths raise a clear temporary error until ticket 22. Ctrl-C works.
- [ ] A few symmetric instances of about 100 cities are proven within 10 s. Names and times are noted under `## Comments`.
