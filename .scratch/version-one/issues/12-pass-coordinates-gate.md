# 12: Pass the coordinates gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Reasons: design ticket [11](../../tsp-solver/issues/11-speed-targets.md).

**What to build:** `solve` is shown to be no worse than the prototype and level with linkern and fast-tsp on coordinates, for round trips and paths.

**Blocked by:** 10, 11

**Status:** ready-for-agent

- [ ] A complete run passes rules 1 to 4 on one core. The results are committed, with the version, the machine and the date.
- [ ] If settings had to be tuned, that was done on generated instances only, never on the benchmark instances. The changed settings and their measured effect are noted under `## Comments`.
- [ ] All tests still pass after any tuning.
- [ ] If a rule cannot be met after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The rules are not relaxed without the user.
- [ ] How far the goals in section 11 are met is noted. They do not block this ticket.
- [x] No other benchmark or build ran at the same time.

## Comments

**2026-12-24, rule 1 on clustered instances is partly chance.** On a single clustered instance with 10,000 cities, this version and the prototype differ by 0.3 to 0.4 points (standard deviation) in either direction, although they are level over 40 instances (0.249 against 0.235, see ticket 09). Five or ten seeds hardly average this out, because all of them begin with the same starting tour. So C10k.0, C31k.0 and C100k.0 can miss rule 1 without a defect. If one does, compare on many generated instances before tuning, and bring the result to the user. The rule itself is unchanged.

**2026-12-24, started, full gate still to run.** The first full run was stopped shortly after its start, because the user wants it to run overnight. It gave no result. In the short mode at `79695e3`, pcb3038 at 1 s missed rule 1 against the prototype, also on repeat (0.343 against 0.219, then 0.358 against 0.246). On generated instances with 3,000 cities, 1 s and one seed, the two are level: this version minus the prototype is +0.013 ± 0.030% on 15 uniform instances (`portgen 3000`, seeds 41 to 55) and -0.013 ± 0.074% on 15 circuit-like ones (`circuit.py 3000`, same seeds). So nothing was tuned.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `gate-coordinates`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). **The gate does not pass** ([report](../results/2026-12-25-gate-coordinates.md)). Every miss below is a second miss, on ten new seeds. Nothing was tuned, as agreed with the user. The runs were alone on the machine (load while measuring at most 1.96, median 1.07).

Median excess in percent, first five seeds:

| Rule | Instance, mode, budget | New | Other |
|---|---|---|---|
| 1 | C10k.0 tour 1 s | 0.967 | prototype 0.696 |
| 1 | xmc10150 tour 10 s | 0.504 | prototype 0.275 |
| 1 | C10k.0 tour 60 s | 0.443 | prototype 0.255 |
| 1 | C31k.0 tour 10 s | 0.759 | prototype 0.520 |
| 1 | C31k.0 tour 60 s | 0.585 | prototype 0.307 |
| 1 | C100k.0 tour 60 s | 1.022 | prototype 0.725 |
| 2 | pcb3038 tour 1 s | 0.312 | fast-tsp 0.178 |
| 3 | C10k.0 fixed start and end 1 s | 0.678 | prototype 0.095 |
| 3 | C10k.0 fixed start 10 s | 0.559 | prototype 0.174 |

**Suspected cause, not checked.** Seven of the nine misses are on clustered instances. The comment on rule 1 above says that single clustered instances are partly chance, but five of these misses are on C10k.0, C31k.0 and C100k.0 with 60 s or a difference of 0.2 points and more, and the two path misses are large. So a real weakness against the prototype on clusters is likely. Next step: compare on many generated clustered instances, round trips and paths, before any tuning.

**Goals:** LKH is not run by the gate, so that goal is not measured. The best rival is still ahead on pla85900 (linkern) and xmc10150 (fast-tsp).

**2026-12-25, evening: compared on generated clustered instances** ([comparison](../results/2026-12-25-cluster-comparison.md)). On 20 instances each of 10,000, 31,623 and 100,000 cities, in the modes and budgets that missed, the mean difference to the prototype is between 0.00% and +0.17%, each within two standard errors. For the paths, and for 31,623 and 100,000 cities, no general loss shows that would explain the misses: they seem to belong to the instances C10k.0, C31k.0 and C100k.0 themselves. Why these instances differ was not checked. **Round trips with 10,000 cities are inconclusive:** +0.10 ± 0.11% at 1 s and +0.17 ± 0.09% at 60 s (gate misses: 0.27 and 0.19 points), so a general loss of the size of the misses is possible there. The misses on xmc10150 and pcb3038 are not explained by this. Nothing was tuned, and the rules are unchanged: what to do with rule 1 on single clustered instances is the user's decision.
