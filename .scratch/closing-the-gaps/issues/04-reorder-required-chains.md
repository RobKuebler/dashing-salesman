# 04: Drop parts whose required edges can be reordered more cheaply

**Spec:** [spec.md](../spec.md). Reasons: [research on Concorde](../research.md#concorde).

**Question:** How much faster does the exact solve get with this check, and does it prove more?

**What to build:** In a branch, 100 to 150 lines. In every part of the search, look at each chain of required edges. If the same cities can be visited more cheaply between the same two ends (3-opt), no optimal tour contains the chain, and the part is dropped.

**Blocked by:** none. Comes after tickets 01 to 03.

**Status:** ready-for-agent

- [ ] **Never a wrong proof:**
  - The other order may use any edge of the instance, not only the short list.
  - It must be cheaper by more than the rounding error, for fractional costs too.
  - Locked edges stay in the chain.
  - Asymmetric instances only use orders that keep every stretch's direction.
- [ ] All existing tests pass, and small instances agree with dynamic programming in all endpoint modes, from bad starting tours too.
- [ ] Measured with and without the check in the same night: the exact gate's instances at 10 s, its goals at 60 s.
- [ ] **Dropped** if kroA200 is still open after 60 s and kroB150 is not at least twice as fast.
- [ ] The user decides whether it goes into the library.

## Comments

**2026-12-26, opened.** The user agreed to "dropped if both kroB150 and kroA200 stay unproven after 60 s". But kroB150 is already proven after 54 to 58 s today ([gate runs](../../version-one/results/2026-12-25-gate-exact.md)), so that condition would always pass. The one above replaces it.
