# 07: stilt1000.20 paths with fixed ends are a little worse than the prototype's

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, asymmetric". Comes from [ticket 20](../../version-one/issues/20-pass-asymmetric-gate.md).

**What to build:** Find out why, and pass rule 2 of the asymmetric gate in this case too.

**Blocked by:** none

**Status:** resolved

- [x] The cause of the difference is found, or what was ruled out is written down.
- [x] Rule 2 passes for stilt with fixed start and end at 10 s, on average over the twelve instances (the user's decision below). Tuning is done on generated instances only, and rules are not relaxed without the user.

## Comments

**2026-12-26, opened.** The user decided to ignore this case for now: it does not block ticket 20. In the [final gate run](../../version-one/results/2026-12-26-gate-asymmetric-final.md) on `0f337f6`, the median excess was 0.286 against 0.112%, and 0.233 against 0.093% on repeat. Over the 15 seeds our paths are 0.085% longer on average, and the medians swing by more than the rule allows, so the case can pass or fail from run to run. Ticket 20's comments list what was ruled out (the prices, the kind of instance, ten setting changes). Not tried: picking 5 of 8 candidates by alpha, as the prototype does.

**2026-12-26, moved** from version one, where it was ticket 28.

**2026-12-26, no general weakness found, nothing changed in the library.** Paths with fixed start and end, 10 s, one core, one run at a time, on 12 generated instances (`stiltgen 1000 SEED 2 1 4 1000000`, seeds 101 to 112) with three seeds each. The benchmark's stilt1000.20 was not used.

| Compared with the prototype `dc9f9aa` | Mean of 12 instances | Better on |
|---|---|---|
| Prototype that takes the 8 cheapest candidates, as we do, instead of 5 by alpha | -0.013 ± 0.027% | 6 of 12 |
| Library (`3b02434`) | -0.018 ± 0.101% | 7 of 12 |

- **Alpha is ruled out.** It was the last known difference that had not been tried.
- **The two are level, but not on single instances.** One instance can be 0.5% longer or shorter in the mean of three seeds, and on 8 of 12 all three seeds agree on the sign. So stilt1000.20 (0.085% on average, 0.14 and 0.17 points in the medians) lies within what single instances do. Why an instance favours one of the two is not known. All seeds share the same prices, candidates and starting tour, which fits.

**For the user:** rule 2 compares this one instance with the prototype, within 0.10 points. A tie on average cannot make it pass reliably. The options are: keep the known miss, or judge rule 2 over several stilt instances. The rule is unchanged, so the second box stays open.

**2026-12-26, the user decided: rule 2 judges stilt by the average over several instances.** Only this rule changes. Built in `gate.py`:

- **Instances:** stilt1000.20 as before, and seeds 23 to 33. Nothing was ever measured on these eleven. Left out: 21 and 22, which ticket 14 of the design used, and 101 to 112, whose result is known and four of which were used for tuning.
- **Runs:** one seed on each instance, for all four modes and both budgets. That takes about 18 minutes instead of 7. A miss costs more than before: the repeat takes 40 minutes for a case of 10 s instead of 3, so 160 if all four modes miss. More seeds hardly help: with seeds 101 to 112, the average is uncertain by 0.11 to 0.14 points with one seed and by 0.10 with three.
- **Limit and repeat** stay the same: at most 0.10 points or 25% above the prototype, and after a miss ten new seeds on all twelve instances decide. For stilt, a miss also stays a miss if the repeat finds better paths, which change the excess of the first round.

**What to expect:** the average of twelve is steadier than one instance, whose results spread by about 0.35 points, but its uncertainty is still about as large as the limit. So a case can still miss by chance. The first real run is still to come.

**2026-12-27, the asymmetric gate passes.** This was the [first real run](../results/2026-12-27-gate-asymmetric.md) with the new rule, with the wheel that has ticket 01's change. Paths with fixed start and end at 10 s missed in the first round (0.412 against 0.254%) and passed on repeat, with ten new seeds on each of the twelve instances: 0.357 against 0.298%, so 0.06 points behind with a limit of 0.10. The other seven stilt cases and rule 1 passed at once. The run took 77 minutes.

**What stays open:** on the repeat, we are still slightly behind the prototype in this one case. The earlier comparison on seeds 101 to 112 showed a tie, so this can be chance, and a later run can miss again.
