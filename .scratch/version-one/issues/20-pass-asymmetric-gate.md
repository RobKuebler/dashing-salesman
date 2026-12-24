# 20: Pass the asymmetric gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, asymmetric". Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [27](../../tsp-solver/issues/27-asymmetric-gate.md).

**What to build:** The gate runner covers asymmetric instances, and `solve` passes.

**Blocked by:** 11, 19

**Status:** ready-for-agent

- [ ] The gate runner runs the eight asymmetric instances at 1 and 10 s, and the prototype with `--mode mix` from the commit in section 11.
- [ ] code253 and stilt1000.20 are included, as round trips and in the three path modes. The setup script generates stilt1000.20 with the command in section 11.
- [ ] A complete run passes both rules on one core. The results are committed, with the version, the machine and the date.
- [ ] If settings had to be tuned, that was done on generated instances only, never on the benchmark instances, and all tests still pass.
- [ ] If a rule cannot be met after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The rules are not relaxed without the user.
- [ ] No other benchmark or build ran at the same time.
