# 17: Cross the tours of all threads

**Question:** With little time, every thread kicks its own copy of the tour, the best one wins and the others are thrown away. Do we beat fast-tsp on four cores if we cross all of them instead?

**Blocked by:** nothing

**Status:** claimed

- [x] Build it on the branch `cross-kicked-tours`, switched by `DS_WAY`.
- [x] Compare it for the same number of kicks, without the clock.
- [x] Timed run against today's `solve` and fast-tsp.
- [ ] It only wins without EAX. Try EAX earlier, with more cities, and with the crossed tour to begin with.
- [ ] Then set the limits between kicks, crossing, mix, combining and pieces, and look at matrices, asymmetric instances and paths.

## The idea

All threads kick the same tour in their own way. The kicks change different places, so EAX splits the difference of two tours into many small loops that have little to do with each other. `cross` takes over every loop that makes the best tour cheaper, not one per child as EAX does. That adds up what the threads gained. Then all threads go on with the result. `cross3` does this three times.

This is not `share10` or `share100` of ticket 15: there the threads took over the best tour, and the gains of the others were lost.

## For the same number of kicks, 2026-12-30

[fixed_kicks.py](../fixed_kicks.py), 4 threads, mean percent against today's kicks ("best thread wins") ± standard error. Load and speed play no part, and the time for crossing is not in it.

| Instance | Kicks per thread | Seeds | 1 crossing | 3 crossings | 10 crossings |
|---|---|---|---|---|---|
| E3000.11 | 3,000 | 4 | -0.127 ± 0.032 | -0.092 ± 0.040 | - |
| E3000.12 | 3,000 | 4 | -0.082 ± 0.038 | -0.062 ± 0.039 | - |
| C3000.11 | 3,000 | 4 | -0.040 ± 0.018 | -0.053 ± 0.018 | - |
| C3000.12 | 3,000 | 4 | -0.062 ± 0.010 | -0.047 ± 0.003 | - |
| E3000.11 | 12,000 | 3 | -0.042 ± 0.006 | -0.049 ± 0.005 | -0.024 ± 0.005 |
| E3000.12 | 12,000 | 3 | -0.040 ± 0.029 | -0.055 ± 0.018 | -0.042 ± 0.032 |
| C3000.11 | 12,000 | 3 | -0.003 ± 0.005 | -0.009 ± 0.005 | -0.008 ± 0.003 |
| C3000.12 | 12,000 | 3 | +0.008 ± 0.009 | -0.010 ± 0.008 | -0.022 ± 0.015 |
| E10000.11 | 10,000 | 2 | -0.098 ± 0.024 | -0.124 ± 0.022 | -0.116 ± 0.023 |
| E10000.12 | 10,000 | 2 | -0.098 ± 0.006 | -0.084 ± 0.004 | -0.077 ± 0.000 |
| C10000.11 | 10,000 | 2 | -0.099 ± 0.063 | -0.114 ± 0.055 | -0.089 ± 0.056 |
| C10000.12 | 10,000 | 2 | -0.044 ± 0.022 | -0.049 ± 0.032 | -0.022 ± 0.020 |

- Three crossings made the mean shorter on all 12 rows, so they are the candidate. Few seeds, so small differences between the columns mean nothing.
- Several shorter searches per thread, crossed at the end, did no better. Neither did starts from random orders. Both are removed.
- From 10,000 cities, today's `solve` searches in pieces and not with these kicks. The table does not say whether crossing beats that.

## Against the clock, 2026-12-30

[crossing.py](../crossing.py), four threads, i5-10300H, 22:53 to 23:30, no failed run. The report was run once meanwhile.

Median percent above the best known tour (worst), 5 seeds:

| Instance | Seconds | today | 3 crossings | 10 crossings | fast-tsp |
|---|---|---|---|---|---|
| pr1002 | 0.2 | 0.152 (0.598) | 0.000 (0.362) | 0.143 (0.369) | 0.220 (0.281) |
| pcb3038 | 0.2 | 0.401 (0.610) | 0.302 (0.498) | 0.388 (0.513) | 0.308 (0.397) |
| pcb3038 | 1 | 0.302 (0.344) | 0.267 (0.302) | 0.275 (0.332) | 0.156 (0.236) |
| pcb3038 | 2 | 0.003 (0.034) | 0.243 (0.272) | 0.247 (0.280) | 0.177 (0.213) |
| fnl4461 | 0.2 | 0.457 (0.531) | 0.336 (0.359) | 0.343 (0.387) | 0.546 (0.632) |
| fnl4461 | 2 | 0.060 (0.075) | 0.186 (0.189) | 0.185 (0.201) | 0.078 (0.149) |
| fnl4461 | 10 | 0.001 (0.003) | 0.080 (0.105) | 0.078 (0.102) | 0.056 (0.067) |
| xmc10150 | 1 | 0.571 (0.972) | 0.553 (0.743) | 0.585 (0.680) | 0.458 (0.564) |
| xmc10150 | 10 | 0.398 (0.546) | 0.240 (0.321) | 0.268 (0.310) | 0.151 (0.292) |
| d18512 | 2 | 0.243 (0.258) | 0.217 (0.232) | 0.205 (0.278) | 0.629 (0.669) |
| d18512 | 10 | 0.141 (0.153) | 0.106 (0.133) | 0.129 (0.137) | 0.261 (0.325) |

Median percent against today (worst), 2 seeds on 4 instances, below 0 is shorter:

| Instances | ms per city | 3 crossings | 10 crossings |
|---|---|---|---|
| uniform | 0.2 | -0.052 (+0.015) | -0.028 (+0.039) |
| uniform | 0.5 | +0.087 (+0.111) | +0.100 (+0.160) |
| uniform | 1 | +0.127 (+0.153) | +0.120 (+0.146) |
| uniform | 2 | +0.094 (+0.103) | +0.099 (+0.117) |
| clustered | 0.2 | +0.048 (+0.372) | -0.040 (+0.289) |
| clustered | 0.5 | -0.002 (+0.046) | +0.021 (+0.044) |
| clustered | 1 | +0.128 (+0.479) | +0.048 (+0.397) |
| clustered | 2 | +0.050 (+0.169) | +0.076 (+0.431) |
| tiny clusters | 0.2 to 2 | -0.011 to +0.003 (+0.006) | -0.011 to +0.001 (+0.004) |

- **Where EAX runs today (from 0.4 ms per city, up to 10,000 cities), crossing is worse** and today's `solve` already beats fast-tsp. It stays.
- **Where it does not run, crossing is better than today** in the median of all 7 rows of the first table. On pr1002, pcb3038 at 0.2 s it won only 3 of 5 seeds.
- **Clustered instances at 0.2 ms per city are open.** With 10,000 cities, single runs lie between -0.43 and +0.37. So crossing cannot replace the pieces yet: the allowed loss is 0.02 points in the median.
- **fast-tsp leads clearly on pcb3038 at 1 s and on xmc10150.** On pcb3038 at 0.2 s, crossing is level with it in the median but won only 1 of 5 seeds.
- pcb3038 at 1 s (0.33 ms per city) is just below the limit for EAX, and xmc10150 just above its 10,000 cities.

## Comments

**2026-12-30:** Prepared, about 40 minutes, alone on the machine. Done the same evening, on the user's word. In `.claude/worktrees/cross-kicked-tours`, with `lib-run` built from the branch:

```bash
~/.cache/dashing-salesman-notebook-venv/bin/python .scratch/closing-the-gaps/crossing.py run .scratch/closing-the-gaps/crossing.jsonl
```

It goes on after a stop. Not in it: 1 crossing, paths, more than 4 threads.

**2026-12-30, later:** Built `mix` and `combine` without their limits, and `feedN`: kick and cross for N percent of the time on all threads, then EAX on all of them, beginning with the result. One run each looked good on pcb3038 at 1 s (0.04 to 0.07% above the optimum) and xmc10150 at 4 s (0.13 to 0.29%). That proves nothing yet. The comparison is ready, about 50 minutes, alone on the machine, with `lib-run` built from this branch:

```bash
~/.cache/dashing-salesman-notebook-venv/bin/python .scratch/closing-the-gaps/earlier_eax.py run .scratch/closing-the-gaps/earlier_eax.jsonl
```

The generated instances, from 0.1 to 1 ms per city and up to 30,000 cities, set the limits.
