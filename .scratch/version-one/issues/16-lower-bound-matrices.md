# 16: Lower bound for matrices

**Spec:** [section 9](../../tsp-solver/spec.md) and [section 7](../../tsp-solver/spec.md) (assignment). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md), [18](../../tsp-solver/issues/18-large-lower-bound.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `lower_bound()` also works for symmetric and asymmetric matrices in every endpoint mode. The assignment problem and the separate prices for leaving and entering a city, built here, are reused by the asymmetric solve (ticket 17) and the exact solve (tickets 21 and 22).

**Blocked by:** 15

**Status:** ready-for-agent

- [ ] The sparse graph for matrices follows section 9, and the check of all pairs goes row by row.
- [ ] The assignment problem is solved completely, with the shortcuts in section 7. Its value is tested against brute force.
- [ ] Asymmetric instances use 1,000 rounds and start from the assignment's prices, or from the equalising prices if one price per city makes the matrix symmetric.
- [ ] If the assignment's own value is higher, that is returned.
- [ ] The prices for leaving and entering are centred, so that they cannot drift apart.
- [ ] Tests on small instances show no bound above the optimum, for symmetric and asymmetric matrices in every endpoint mode, including ties and missing connections at 1e9.
- [ ] Time and memory at 10,000 cities are measured for both kinds and noted under `## Comments`.

## Comments

**2026-12-24, started, then interrupted.** The work so far is on the local branch `t16-matrix-bound` (`8b3a098`): the assignment problem, and the bound for matrices with its row-by-row check. More changes and tests lie uncommitted in the worktree `.claude/worktrees/t08-city-prices-1a21f1`. Nothing of it is reviewed or merged, so all boxes stay open.
