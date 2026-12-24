# 17: Asymmetric round trips without reversals

**Spec:** [section 7](../../tsp-solver/spec.md). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `solve` works for round trips on asymmetric matrices from 15 cities on, using the search that never reverses a stretch. The matrix is never converted to a symmetric one.

**Blocked by:** 16

**Status:** ready-for-agent

- [ ] Prices come from the assignment problem and then up to 300 rounds with 1-trees, at most 20% of the budget. They count only if the tree is still better after adding the arcs that became cheap.
- [ ] Candidates are the 8 cheapest arcs out of and into each city, by cost plus prices, with ties broken at random.
- [ ] The search exchanges 3 or 5 edges, and kicks swap two neighbouring stretches, with the settings in section 7.
- [ ] The array, the kick-and-undo loop and the time budget are shared with the symmetric search.
- [ ] A budget shorter than the setup is overrun, and a valid tour is returned.
- [ ] Fixed-kicks mode gives the same result twice.
- [ ] Tests check every move and undo against a full recalculation, and the search passes the quality limit from section 11 against dynamic programming.
- [ ] Asymmetric round trips no longer raise the temporary error. Asymmetric paths still do until ticket 19.
- [ ] Symmetric instances do not get slower: time per kick in fixed-kicks mode stays within measuring noise.
