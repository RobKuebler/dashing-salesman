# 17: Cross the tours of all threads

**Question:** With little time, every thread kicks its own copy of the tour, the best one wins and the others are thrown away. Do we beat fast-tsp on four cores if we cross all of them instead?

**Blocked by:** nothing

**Status:** claimed

- [x] Build it on the branch `cross-kicked-tours`, switched by `DS_WAY`.
- [x] Compare it for the same number of kicks, without the clock.
- [ ] Night run against today's `solve` and fast-tsp, see the comments.
- [ ] If it wins: set the limits between kicks, crossing, mix, combining and pieces, and look at matrices, asymmetric instances and paths.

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

## Comments

**2026-12-30:** Prepared for the night, about 45 minutes, alone on the machine. In `.claude/worktrees/cross-kicked-tours`, with `lib-run` built from the branch:

```bash
~/.cache/dashing-salesman-notebook-venv/bin/python .scratch/closing-the-gaps/crossing.py run .scratch/closing-the-gaps/crossing.jsonl
```

It goes on after a stop. Not in it: 1 crossing, paths, more than 4 threads.
