# 12: Pass the coordinates gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Reasons: design ticket [11](../../tsp-solver/issues/11-speed-targets.md).

**What to build:** `solve` is shown to be no worse than the prototype and level with linkern and fast-tsp on coordinates, for round trips and paths.

**Blocked by:** 10, 11

**Status:** resolved

- [ ] A complete run passes rules 1 to 4 on one core. The results are committed, with the version, the machine and the date.
- [x] If settings had to be tuned, that was done on generated instances only, never on the benchmark instances. The changed settings and their measured effect are noted under `## Comments`.
- [x] All tests still pass after any tuning.
- [x] If a rule cannot be met after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The rules are not relaxed without the user.
- [x] How far the goals in section 11 are met is noted. They do not block this ticket.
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

**2026-12-26, searched for the cause, nothing changed in the solver** (the user was asleep, so it was decided without them to keep the solver as it is). All tuning runs used generated instances. Benchmark instances were only used to look for the cause.

- *Spread per seed, from the 2026-12-25 run:* the C10k.0 paths vary much between seeds, at fixed start and end 1 s for this version from 0.06 to 1.24% above the best path. At fixed start 10 s the seeds fall into two groups, near the best path or well above it, and the prototype is almost always in the good one. On C31k.0, C100k.0 (60 s) and xmc10150 (10 s) this version is steadily 0.2 to 0.3 points worse, with little spread between seeds.
- *One known difference to the prototype:* a route kick here needs two long edges, measured without city prices. The prototype needs three, with prices. On xmc10150 at 10 s this version spends 5.6 of 9.4 s on route kicks. It is not the cause: on 6 generated circuit-like instances with 10,000 cities the two solvers are level at 10 s (+0.004 ± 0.134%), the prototype's rule changes nothing (-0.005 ± 0.057%), and without route kicks the result is worse (+0.167 ± 0.046%).
- *Settings tried* on 12 to 28 generated instances (uniform, clustered, circuit-like), at 10 s with 10,000 and 31,623 cities and at 1 s with 3,000 and, for the candidates, 10,000: walk length, share of route kicks, start temperature, exchange breadth and depth, cities to compare, long-edge limit, number and choice of candidates. None gained 0.1% or more in a way that held on fresh instances. More candidates (10 or 12 instead of 8) gained about 0.1% at 10 s and lost about 0.1% at 1 s, and section 5 of the spec fixes 8.

**Suspected cause, not proven.** All seeds of one instance start from the same prices, candidates and starting tour. So a single instance can sit a few tenths above or below the prototype in every seed, while the two are level over many generated instances. This fits the comparisons of 2026-12-25. It is weakest for C100k.0 at 60 s, where the difference (0.3 points in the 2026-12-25 run, 0.24 to 0.28 now) is larger than what generated instances of that size show (-0.000 ± 0.030%). It was not checked for the pcb3038 misses or for xmc10150 at 1 s against linkern.

**2026-12-26, measured again** on `7f3e3cf` (i5-10300H). **The gate still does not pass** ([report](../results/2026-12-26-gate-coordinates.md)). The coordinate search is the same code as in the run of 2026-12-25 (`97bdad5`). No other build or benchmark ran, but the load while measuring was higher than then (median 1.67 against 1.07, at most 3.05). The clock speed was about the same (median 3588 against 3600 MHz).

Cases that missed twice, median excess in percent over the first five seeds, then over ten new ones:

| Rule | Instance, mode, budget | New | Other | New, repeat | Other, repeat |
|---|---|---|---|---|---|
| 1 | pcb3038 tour 10 s | 0.225 | prototype 0.085 | 0.218 | 0.100 |
| 1 | xmc10150 tour 10 s | 0.493 | prototype 0.292 | 0.428 | 0.321 |
| 1 | C31k.0 tour 10 s | 0.693 | prototype 0.548 | 0.717 | 0.483 |
| 1 | C31k.0 tour 60 s | 0.551 | prototype 0.357 | 0.603 | 0.361 |
| 1 | C100k.0 tour 60 s | 0.978 | prototype 0.742 | 0.953 | 0.677 |
| 2 | pcb3038 tour 1 s | 0.310 | fast-tsp 0.178 | 0.355 | 0.190 |
| 2 | xmc10150 tour 1 s | 0.969 | linkern 0.690 | 0.912 | 0.770 |
| 2 | pcb3038 tour 10 s | 0.225 | fast-tsp 0.052 | 0.218 | 0.100 |
| 3 | C10k.0 fixed start and end 1 s | 0.545 | prototype 0.099 | 0.728 | 0.248 |
| 3 | C10k.0 fixed start 10 s | 0.960 | prototype 0.076 | 0.973 | 0.118 |

C10k.0 round trips passed rule 1 this time at 1 and 60 s, with the same code: that part of the misses changes from run to run. C31k.0, C100k.0, xmc10150 at 10 s, pcb3038 at 1 s against fast-tsp and the two C10k.0 paths missed in both runs.

**Goals:** LKH is not run by the gate, so that goal is not measured. The goal against the best rival on pla85900 and xmc10150 is not met at any budget: pla85900 10 s 0.836 against linkern 0.357, 60 s 0.549 against 0.222; xmc10150 1, 10 and 60 s 0.969, 0.493 and 0.271 against fast-tsp 0.641, 0.204 and 0.130.

**Tests** on the same code: 177 Rust tests and the doc test pass (3 ignored), 259 Python tests pass (1 skipped), clippy is clean.

**Decided by the user on 2026-12-26:** the rules stay as they are. Rules 1 and 3 keep comparing single instances with the prototype, so this ticket stays open until a complete run passes.

**2026-12-26, closed by the user's decision.** The misses of the last run are accepted for now and moved to [ticket 29](../../closing-the-gaps/issues/01-coordinates-gate-misses.md). The boxes stay as they are: the gate has not passed. The rules are unchanged.
