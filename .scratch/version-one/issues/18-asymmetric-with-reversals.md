# 18: Asymmetric search with reversals, and the choice between both

**Spec:** [section 7](../../tsp-solver/spec.md). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md), [25](../../tsp-solver/issues/25-asymmetric-pick.md) and [26](../../tsp-solver/issues/26-mix-endpoint-modes.md).

**What to build:** `solve` picks the better of two searches for each asymmetric round trip. Nearly symmetric matrices, where the search without reversals is weak, get good tours too.

**Blocked by:** 17

**Status:** ready-for-agent

- [ ] The search with reversals is the symmetric matrix search on the average of both directions. The exact cost of a reversal comes from running sums in blocks of 128, tested against a full recalculation.
- [ ] If one price per city makes the matrix symmetric, only the search with reversals runs.
- [ ] If the assignment bound is at most 7% below the 1-tree value, only the search without reversals runs. If it is further below, both get a tenth of the remaining time, and the better one continues from its tour.
- [ ] One matrix is rewritten in place between the two searches, with the space for a dummy city reserved beforehand. After both rewrites, the matrix is as it was, within rounding.
- [ ] 10,000 cities need about 0.8 GB besides the user's own matrix. The measured value is noted under `## Comments`.
- [ ] In fixed-kicks mode the share of time for trying both searches is fixed too, so results stay repeatable.
- [ ] Tests cover all three outcomes of the choice, and the quality limit from section 11 holds with the choice switched on.
