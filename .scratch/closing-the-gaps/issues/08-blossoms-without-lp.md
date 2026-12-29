# 08: Blossoms inside the 1-tree bound, without an LP solver

**Spec:** [spec.md](../spec.md). Comes from [ticket 05](05-measure-cuts.md).

**Question:** Do blossom cuts with their own prices make `solve_exact` prove faster?

**What to build:** A throwaway prototype outside the library. It finds violated blossoms, gives each a price of at least 0 next to the city prices, and adjusts all prices step by step. For round trips and all path modes, on symmetric and asymmetric instances wherever possible. On asymmetric ones a blossom counts an edge in both directions together.

**Blocked by:** none. Measure only after the gate run of ticket 01 is finished.

**Status:** ready-for-agent

- [ ] **Self-check:** no bound is above the optimum.
- [ ] **Step 1, root only,** on pr76, pr136, kroB150, kroA200 and the two generated 200-city instances of ticket 05: gap and time, against our root bound and the LP figures of ticket 05.
- [ ] **Go on** if the gap gets smaller at all.
- [ ] **Paths and asymmetric:** steps 1 and 2 are also run on paths (all modes) and on asymmetric instances. Where blossoms can't be used or don't help, the report says why, and they stay switched off there.
- [ ] **Step 2, whole search:** time to prove, with and without blossoms, on the same instances and on easy ones below 100 cities.
- [ ] **Success** if hard instances are proven clearly faster, or ones that stay open now get proven, without making the easy ones noticeably slower. A smaller gap alone does not count.
- [ ] **Never worse within the same time limit:** with blossoms, no fewer instances are proven, and where one stays open, its remaining gap is no larger and its tour no longer.
- [ ] With these numbers the user decides whether it goes into the library.

## Comments

**2026-12-28, opened.** Ticket 05's rule pointed to an LP solver, because blossoms alone left kroA200 at 0.335%, above its 0.3%. The user decided against the solver and wants to try blossoms without it. No minimum gain for step 1: only the time to prove decides.
