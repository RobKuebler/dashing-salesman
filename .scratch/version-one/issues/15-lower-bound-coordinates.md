# 15: Lower bound for coordinates

**Spec:** [section 9](../../tsp-solver/spec.md), [section 8](../../tsp-solver/spec.md) (rounding margin) and [section 11](../../tsp-solver/spec.md) (gate). Reasons: design ticket [18](../../tsp-solver/issues/18-large-lower-bound.md).

**What to build:** `lower_bound()` returns a cost that no tour or path of the instance can beat, for coordinates in every endpoint mode, within seconds at 100,000 cities.

**Blocked by:** 08, 11

**Status:** ready-for-agent

- [ ] The bound is calculated as in section 9: sparse graph, 100 rounds with the price routine from ticket 08, extra steps for whole clusters, and the check of all pairs with the k-d tree.
- [ ] The extra steps for clusters are not used by `solve`.
- [ ] The rounding margin is subtracted, and the result is rounded up for whole-number costs. An edge's key is the same from both ends.
- [ ] The fallback works: the tree without prices is also calculated after a full check, and the higher value is returned.
- [ ] Paths leave the invented city out of the tree, as described in section 9.
- [ ] The result is the same on every run. 1 city and all cities in one place work, and Ctrl-C works.
- [ ] Tests on small instances show no bound above the optimum from dynamic programming, in any endpoint mode and with all three metrics. The k-d tree check is tested against checking every pair directly.
- [ ] The gate runner has the lower bound gate from section 11, and it passes.
- [ ] Time and memory at 1 million cities are measured and noted under `## Comments`.
