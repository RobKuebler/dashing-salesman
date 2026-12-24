# 23: Pass the exact gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Exact solve". Reasons: design tickets [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** The gate runner covers the exact solve, and `solve_exact` passes on the 143 instances.

**Blocked by:** 02, 11, 22

**Status:** ready-for-agent

- [ ] The gate runner runs all 143 instances from ticket 02 with 10 s each, including the start, and compares with the reference costs.
- [ ] No proof is wrong, and no bound is above a known optimum.
- [ ] Each group in the table in section 11 reaches its minimum number of proofs.
- [ ] The results are committed, with the version, the machine and the date.
- [ ] If a group misses its minimum after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The minimum is not lowered without the user.
- [ ] How far the exact solve's goals in section 11 are met is noted. They do not block this ticket.
- [ ] No other benchmark or build ran at the same time.
