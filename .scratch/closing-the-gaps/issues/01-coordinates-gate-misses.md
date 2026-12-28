# 01: The coordinates gate misses 10 cases

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, coordinates". Comes from [ticket 12](../../version-one/issues/12-pass-coordinates-gate.md).

**What to build:** A complete run of the coordinates gate passes rules 1 to 4.

**Blocked by:** none

**Status:** ready-for-agent

- [x] **Route kicks:** the library is measured on xmc10150 at 10 s, five seeds, as it is, without route kicks, and with their share of the time scaled by the number of long edges. The number of long edges is logged, also on pcb3038 and d18512.
- [x] **Unlucky setup:** pcb3038 is measured at 10 s, five seeds, as it is and with x and y swapped, for us and for fast-tsp. If our median moves by about 0.1 points, the setup is a cause.
- [x] The cause of the misses is found, or what was ruled out is written down.
- [x] `circuit.py` can make instances with 2 to 10 long edges. Every number in the fix is set on generated instances, not on xmc10150.
- [x] What is confirmed is fixed in the library. Uniform and clustered instances lose at most 0.02 points.
- [ ] A complete run passes rules 1 to 4 on one core. Rules are not relaxed without the user.

A release needs its own yes from the user.

## Comments

**2026-12-26, opened.** The user accepted the misses for now: they do not block ticket 12. Missed twice in the [last run](../../version-one/results/2026-12-26-gate-coordinates.md) on `7f3e3cf`:

| Rule | Cases |
|---|---|
| 1, against the prototype | pcb3038 10 s, xmc10150 10 s, C31k.0 10 and 60 s, C100k.0 60 s |
| 2, against linkern and fast-tsp | pcb3038 1 and 10 s (fast-tsp), xmc10150 1 s (linkern) |
| 3, paths | C10k.0 fixed start and end 1 s, C10k.0 fixed start 10 s |

Ticket 12's comments list what was tried. Its suspected cause, not proven: every seed of an instance starts from the same tour, so a single instance can sit a few tenths above or below the prototype.

**2026-12-26, moved** from version one, where it was ticket 29, and extended after the [research](../research.md#fast-tsp). Main suspect for xmc10150: route kicks use up to 60% of the time although hardly any long edge is left. Ticket 12 ruled that out, but on circuits with far more long edges. A possible share is `min(0.6, 0.015 x number of long edges)`, which leaves C10k.0 with its roughly 40 long edges unchanged. The user allowed the fix in the library, because it repairs a regression.

**2026-12-26, the share of route kicks and the setup are ruled out, the temperature of route kicks is changed.** All with [measure.py](../measure.py), one run at a time, percent against `main` (`3b02434`); negative is shorter. The complete gate run is still to come.

**Ruled out:**

- **Too much time for route kicks:** xmc10150 at 10 s, five seeds, has a median excess of 0.433% as it is (7 long edges at the end), 0.504% without route kicks and 0.444% with their share scaled down. On 8 generated circuits with 7 to 23 long edges, a share of 0.5, 1.5 or 3% per long edge gains 0.026, 0.016 and 0.029%, each ± 0.01. That is too little to explain a miss of 0.1 points, so the share stays.
- **Long edges on the others:** pcb3038 has none and d18512 one, so route kicks hardly run there.
- **An unlucky setup on pcb3038:** with x and y swapped, our mean moves by 0.035% (fast-tsp's by 0.01%). fast-tsp stays 0.09 and 0.07% ahead. So this miss is real, and its cause is still open.

**Found:** a route kick was accepted at the same temperature as a local kick, at first 0.1 mean edges, although it changes edges of more than 5 mean edges. So only routes that got cheaper at once were kept. All seeds begin with the same tour, so they often got stuck in the same route. That fits single instances sitting a few tenths above the prototype.

**Changed:** the temperature of route kicks starts at 4 mean edges per millisecond of budget per city, at most at 4. The rule was chosen on 48 generated instances with 3,000 and 16 with 10,000 cities. Then it was confirmed on others, clustered (`portcgen`) and circuits (`circuit.py`), one core:

| Cities, budget | Instances | Change |
|---|---|---|
| 3,000, 1 s | 32 | +0.019 ± 0.026% |
| 3,000, 3 s | 32 | -0.083 ± 0.029% |
| 3,000, 18 s | 16 | -0.095 ± 0.093% |
| 10,000, 1 s | 24 | -0.091 ± 0.048% |
| 10,000, 10 s | 24 | -0.080 ± 0.041% |
| 10,000, 60 s | 6 | -0.099 ± 0.056% |
| 31,623, 10 s | 8 | -0.058 ± 0.046% |
| All | 142 | **-0.061 ± 0.018%** |

Most of it comes from a few large gains: the median is -0.03%, and 79 of 142 are better.

- **Uniform,** 10,000 cities, 10 s, 4 instances: -0.013 ± 0.004%. They have no long edges, so nothing should change there.
- **Clustered alone:** no size and budget is worse by more than 0.014% on average.
- **Circuits with few long edges,** 4 instances: +0.001 ± 0.026%.
- **Paths:** fixed ends -0.039 ± 0.031% (36), free ends -0.086 ± 0.048% (24; corrected on 2026-12-27, the first figure of -0.235% wrongly included the way back to the start).
- **Four threads,** 10,000 cities: -0.096 ± 0.041% at 10 s (24), -0.025 ± 0.023% at 3 s (32).

Also tried on 16 instances and not better: 1 or 16 ways to reconnect instead of 4, and 4 or 16 close edges instead of 8.

**2026-12-27, the complete gate still fails, with 11 cases instead of 10.** [Run](../results/2026-12-26-gate-coordinates.md) of 2026-12-26 with the change above. Median excess in percent on repeat, over ten seeds:

| Rule | Case | Ours | Theirs | Before the change |
|---|---|---|---|---|
| 1 | C10k.0, 1 s | 1.123 | 0.566 | passed |
| 1 | pcb3038, 10 s | 0.204 | 0.100 | missed |
| 1 | xmc10150, 10 s | 0.403 | 0.292 | missed |
| 1 | xmc10150, 60 s | 0.247 | 0.116 | passed on repeat |
| 1 | C31k.0, 10 s | 0.770 | 0.533 | missed |
| 1 | C31k.0, 60 s | 0.533 | 0.398 | missed |
| 2 | pcb3038, 1 s, fast-tsp | 0.346 | 0.184 | missed |
| 2 | xmc10150, 1 s, linkern | 0.895 | 0.747 | missed |
| 3 | C10k.0, fixed start and end, 1 s | 1.045 | 0.375 | missed |
| 3 | C10k.0, fixed start, 10 s | 0.551 | 0.052 | missed, 0.973 |
| 3 | C10k.0, free ends, 10 s | 0.364 | 0.194 | passed |

C100k.0 at 60 s and pcb3038 at 10 s against fast-tsp missed before and pass now.

**2026-12-27, no general weakness: on new instances, the library is level with the prototype or better.** To find out whether the misses are a weakness or single instances, both were compared on instances that were never used before, one core, one seed (two for 10,000 cities at 1 s). Percent against the prototype, negative is shorter:

| Kind | Cities, budget | Instances | Difference |
|---|---|---|---|
| Clustered | 10,000, 1 s | 12 | -0.003 ± 0.063% |
| Clustered | 10,000, 10 s | 12 | +0.012 ± 0.078% |
| Clustered | 31,623, 10 s | 12 | -0.019 ± 0.038% |
| Circuits | 10,000, 1 s | 12 | -0.127 ± 0.046% |
| Circuits | 10,000, 10 s | 12 | -0.088 ± 0.053% |
| Circuits on a grid | 3,000, 10 s | 12 | -0.060 ± 0.032% |
| Circuits on a grid | 10,000, 10 s | 12 | -0.088 ± 0.036% |

Paths on the 12 clustered instances with 10,000 cities:

| Mode | 1 s | 10 s |
|---|---|---|
| Fixed start and end | +0.084 ± 0.080% | -0.048 ± 0.101% |
| Fixed start | -0.083 ± 0.105% | -0.052 ± 0.085% |
| Free ends | -0.055 ± 0.081% | +0.054 ± 0.105% |

- **Single clustered instances spread widely:** round trips from -0.51 to +0.46%, paths from -0.62 to +0.79%. More seeds don't help, because all seeds of an instance share start, prices and candidates. The gate's limit is 0.10 points or 25%, and it uses one instance per size.
- **The gate's own instances are on the bad side of that spread:** C10k.0 is up to 0.67 points behind, C31k.0 0.14 to 0.24. pcb3038 (0.10) and xmc10150 (0.11 to 0.13) are behind in every run, but circuits like them are not. Why exactly these are, is not known.
- **Not covered:** 60 s, and rule 2 against linkern and fast-tsp. Two misses belong to rule 2: pcb3038 and xmc10150 at 1 s.
- **Ticket 01's change holds:** on the clustered instances and the circuits without a grid, the library is 0.051 ± 0.020% shorter than before it.

**For the user:** rules 1 and 3 can't pass reliably with one instance per case, although library and prototype are level on average. The options are: keep the known misses, or judge these cases by the average over about 12 instances of their kind, as you decided for stilt in [ticket 07](07-stilt-fixed-ends.md). I recommend the average. The real instances pcb3038 and xmc10150 would then only be reported. The rules are unchanged, so the last box stays open.

**2026-12-27, the user decided: rules 1 and 3 judge clustered instances and circuits by the average over twelve instances.** Built in `gate.py`; rule 2 is unchanged.

- **Clustered:** C10k, C31k and C100k, each the instance used so far and the unused seeds 601 to 611. In rule 1, C10k.0, C31k.0 and C100k.0 no longer count alone. In rule 3, C10k replaces C10k.0.
- **Circuits:** G3k and G10k, circuits on a grid with 3,000 and 10,000 cities, seeds 601 to 612, also unused. In rule 1 they replace pcb3038 and xmc10150, which are still measured and reported.
- **As before:** uniform instances and the other real ones stay single. So do all comparisons with linkern and fast-tsp, so the two misses of rule 2 (pcb3038 and xmc10150 at 1 s) are likely to stay.
- **Limit and repeat** are unchanged: at most 0.10 points or 25% above the prototype, and after a miss ten new seeds on all twelve instances decide.
- **Time:** the first round takes 5.9 hours instead of 3.8. A repeat costs more: 40 minutes per group at 10 s, but 4 hours at 60 s. If all five groups miss there, the repeats alone take 20 hours.
- **Slightly stricter than for single instances:** the new instances have no known best tour, so their excess is measured against the best tour of all runs. That makes it smaller, and mostly the 0.10 points apply instead of the 25%. A miss at 60 s can come from this.
- **Also fixed:** after a miss, the repeat now always decides. Before, a better path found by the repeat could raise the first round's excess so far that a confirmed miss ended as passed. None of the saved gate reports was affected.

Still to do: one complete run, at night. Nothing was measured on the new instances yet.

**2026-12-28, first round of the gate with the averaged rules: 4 misses, not yet repeated.** [Report](../results/2026-12-28-gate-coordinates.md) on `b0df93b`. The user stopped the run after the first round (954 runs, 80 of 520 repeat runs done), so the rules have no verdict and the last box stays open.

| Rule | Case | Ours | Theirs |
|---|---|---|---|
| 1 | C31k average, 10 s | 0.386 | 0.264 (prototype) |
| 2 | pcb3038, 1 s | 0.312 | 0.163 (fast-tsp) |
| 2 | xmc10150, 1 s | 0.824 | 0.690 (linkern) |
| 3 | C10k average, fixed start, 1 s | 0.622 | 0.480 (prototype) |

Every other case passed or is exempt. Left: only the repeat of these four, about 45 minutes.

**2026-12-28, the repeats are done: the gate still fails, with 3 cases instead of 11.** [Report](../results/2026-12-28-gate-coordinates.md), replaces the first-round table above. Median excess in percent on repeat:

| Rule | Case | Ours | Theirs | Short of the limit by |
|---|---|---|---|---|
| 1 | C31k average, 10 s | 0.472 | 0.290 (prototype) | 0.08 |
| 2 | pcb3038, 1 s | 0.352 | 0.194 (fast-tsp) | 0.06 |
| 2 | xmc10150, 1 s | 0.904 | 0.747 (linkern) | 0.06 |

Rule 3 passes (fixed start on the C10k average at 1 s passed on repeat). The two rule 2 misses were expected. New is that C31k misses also as an average over 12 instances, so this one is not the bad luck of a single instance.

**2026-12-28, looked into C31k at 10 s: cause not found.** Instances C31k 0, 604, 605, 607, 610 and 611, two seeds, one core, library (`main`) against the gate's prototype (`d1d3fbe`). Positive means the library is longer.

- **Reproduced:** +0.31 ± 0.05%. In the saved gate runs the loss is only at 10 s (+0.17 on all twelve instances, +0.01 at 60 s).
- **Time barely helps:** on C31k.610, one seed, the library ends at 60.56 million at 10 s and 60.46 at 30 s. The prototype has 60.31 at 10 s.

**Ruled out:**

| Suspect | What was seen |
|---|---|
| Slower setup | both first tours are done after about 2 s |
| First local search | 1.0% worse than the prototype's on 607, but 0.1% better on 604 and 611 |
| Neighbour lists | 99% the same, and about as many tour edges outside them |
| Route kicks | without them in both, the gap stays (+0.24 ± 0.10%) |
| Route-kick temperature 0.1 or 2.5, share 0.3 or 0.8 | none clearly better |
| Local-kick temperature 0.115 to 0.3 instead of 0.1 | -0.02 to -0.05 ± 0.05% |

**Left to check:** city prices, which also decide where the local search stops looking; how the first tour is joined at the end (the library's is 0.45% longer on 610, without prices there); and the tour array and local search themselves. The next step would be to run one solver's search from the other's first tour and prices.
