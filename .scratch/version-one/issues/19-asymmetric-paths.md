# 19: Asymmetric paths

**Spec:** [section 7](../../tsp-solver/spec.md), "Paths". Reasons: design tickets [17](../../tsp-solver/issues/17-endpoint-modes.md) and [26](../../tsp-solver/issues/26-mix-endpoint-modes.md).

**What to build:** `solve` works on asymmetric matrices in the three path modes. With this, it covers every kind of instance.

**Blocked by:** 10, 18

**Status:** ready-for-agent

- [ ] The search without reversals uses the changed matrices in section 7 and no locks.
- [ ] The search with reversals uses the locked edge and dummy city from ticket 10, with a direction on the lock, and keeps the per-city share of the direction differences.
- [ ] The bounds behind the choice between both searches are calculated on the changed matrix.
- [ ] Still only one matrix is held, rewritten in place.
- [ ] Paths keep their direction: with a fixed start and end, the returned order runs from start to end.
- [ ] Neither the dummy city nor a changed cost appears in the returned order or cost.
- [ ] In every path mode, tests check moves and undo against a full recalculation, and the quality limit from section 11 holds.
- [ ] The temporary error from ticket 03 is gone completely.
