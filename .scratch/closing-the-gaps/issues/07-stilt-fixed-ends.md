# 07: stilt1000.20 paths with fixed ends are a little worse than the prototype's

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, asymmetric". Comes from [ticket 20](../../version-one/issues/20-pass-asymmetric-gate.md).

**What to build:** Find out why, and pass rule 2 of the asymmetric gate in this case too.

**Blocked by:** none

**Status:** ready-for-agent

- [ ] The cause of the difference is found, or what was ruled out is written down.
- [ ] Rule 2 passes for stilt1000.20 with fixed start and end at 10 s. Tuning is done on generated instances only, and rules are not relaxed without the user.

## Comments

**2026-12-26, opened.** The user decided to ignore this case for now: it does not block ticket 20. In the [final gate run](../../version-one/results/2026-12-26-gate-asymmetric-final.md) on `0f337f6`, the median excess was 0.286 against 0.112%, and 0.233 against 0.093% on repeat. Over the 15 seeds our paths are 0.085% longer on average, and the medians swing by more than the rule allows, so the case can pass or fail from run to run. Ticket 20's comments list what was ruled out (the prices, the kind of instance, ten setting changes). Not tried: picking 5 of 8 candidates by alpha, as the prototype does.

**2026-12-26, moved** from version one, where it was ticket 28.
