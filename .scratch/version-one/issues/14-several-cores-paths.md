# 14: Several cores for paths

**Spec:** [section 6](../../tsp-solver/spec.md) and [section 11](../../tsp-solver/spec.md), "Several cores". The user added paths on 2026-12-24, see the comments in design ticket [24](../../tsp-solver/issues/24-assemble-spec.md).

**What to build:** `solve` also uses several cores for paths given as coordinates with at least 10,000 cities. The release check for several cores exists and passes. Paths were never built in parallel, not even in the prototype.

**Blocked by:** 11, 13

**Status:** ready-for-agent

- [ ] All three path modes run on several threads. Suggested: cut only the real path and leave the dummy city and the locked edge out of all pieces.
- [ ] The result is always a valid path with the right ends and cost, and a fixed number of kicks and threads gives the same result twice.
- [ ] The gate runner has the check for several cores: E100k.0 and pla85900, 10 s, three seeds, and the median cost with 4 threads lower than with 1, for round trips and each path mode.
- [ ] Round trips pass the check.
- [ ] Every path mode passes too. If one does not after a serious attempt, all paths use one core in version one, as section 13 allows, and the numbers are noted under `## Comments`.
