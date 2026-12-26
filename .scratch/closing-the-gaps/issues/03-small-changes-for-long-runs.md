# 03: Small changes for long runs

**Spec:** [spec.md](../spec.md). Reasons: [research on newer heuristics](../research.md#newer-heuristics) and [fast-tsp](../research.md#fast-tsp).

**Question:** Which of three small changes shorten the tours at 10 and 60 s?

**What to build:** Each one behind a flag in `tsp-solver/prototype-core-search/`, measured alone, then the useful ones together.

1. **More candidates when there is time:** 12 per city instead of 8 if the budget is above about 1 ms per city. Ticket 12 of version one measured about 0.1 points gained at 10 s and as much lost at 1 s, but never made it depend on the budget.
2. **Slower cooling at the end:** the temperature falls geometrically to 1% of its start, or to another low end, instead of linearly to 0. About 3 lines.
3. **A looser gain rule:** one step of a move may have no gain if the step before had one. About 5 lines.

**Blocked by:** 01

**Status:** wontfix

- [ ] Measured on fresh generated instances (uniform, clustered, circuits from tickets 01 and 02) with 3,000 to 100,000 cities, at 1, 10 and 60 s, five seeds.
- [x] Each change is dropped if it gains less than 0.02 points in the median at 10 and 60 s, or costs uniform or clustered instances more than 0.02 at any budget.
- [x] The user decides what goes into the library. More than 8 candidates changes section 5 of the version-one spec.

## Comments

**2026-12-26, opened.** Waits for ticket 01, because a changed share of route kicks changes what these are compared with.

**2026-12-26, code ready, nothing measured.** Four flags in the prototype, all off by default, usable alone and together, also with `--on` from ticket 02:

- **`--more 12`:** 12 candidates instead of `--cand` if the budget is at least 1 ms per city. "At least" and not "above", so that 10,000 cities at 10 s count.
- **`--geo 1`:** the temperature falls geometrically to 1% of its start. `--low 0.05` sets another share.
- **`--loose 1`:** one step of a move may have no gain if the step before had one, at most once per move. The first step always needs a gain. The narrow chain of `--tail` keeps the strict rule.

`--more 12` alone changes less than it seems: `--breadth 8,8,3` still looks at only the 8 cheapest of the 12, and only the kicks use all of them. `--breadth 12,12,3` searches all 12, and with 8 candidates it means the same as `8,8,3`. So measure both.

`proto`, TEMP and how to read the output: see the comments of [ticket 02](02-search-on-after-four-edges.md). For every instance F, budget T (1, 10, 60) and seed S (1 to 5):

```bash
proto $F $T $S $TEMP
proto $F $T $S $TEMP --more 12
proto $F $T $S $TEMP --more 12 --breadth 12,12,3
proto $F $T $S $TEMP --geo 1
proto $F $T $S $TEMP --loose 1
proto $F $T $S $TEMP --more 12 --breadth 12,12,3 --geo 1 --loose 1
```

Below 1 ms per city the `--more` runs do exactly the same as the plain run and can be skipped: 3,000 cities at 1 s, 30,000 at 10 s, 100,000 at any of the three budgets.

Fresh instances, seeds 21 to 23, none used before in `work/tune` or `work/inst`, run from `.scratch/tsp-solver/bench`:

```bash
for N in 3000 10000 30000 100000; do for I in 21 22 23; do work/codes/portgen $N $I > $DIR/E$N.$I.tsp; work/codes/portcgen $N $I > $DIR/C$N.$I.tsp; python circuit.py $N $I grid > $DIR/G$N.$I.tsp; done; done
```

Ticket 01's circuits with few long edges come on top, with its own option of `circuit.py`.

**2026-12-26, measured and dropped.** No change gains 0.02 points in the median, at 10 or at 60 s. Nothing goes into the library; the user left the decision to the agent. The flags stay on `claude/gaps-t02-t03-search-f443a1` (`6ddd0d7`).

With [measure.py](../measure.py), one core, one run at a time, 10,000 cities, one seed per instance, percent against the plain prototype (negative is shorter). Each figure is the mean, for all instances also the median:

| Change | Budget | Uniform | Clustered | Grid circuits | All | Median |
|---|---|---|---|---|---|---|
| `--more 12` | 10 s | +0.011 ± 0.007 | -0.076 ± 0.191 | +0.033 ± 0.042 | -0.011 ± 0.063 | +0.012 |
| `--more 12 --breadth 12,12,3` | 10 s | +0.028 ± 0.007 | -0.139 ± 0.225 | +0.040 ± 0.033 | -0.024 ± 0.075 | +0.028 |
| `--geo 1` | 10 s | +0.021 ± 0.007 | -0.056 ± 0.153 | -0.016 ± 0.035 | -0.017 ± 0.050 | +0.004 |
| `--loose 1` | 10 s | +0.034 ± 0.009 | -0.042 ± 0.082 | +0.028 ± 0.024 | +0.007 ± 0.028 | +0.022 |
| `--more 12` | 60 s | +0.019 ± 0.010 | +0.066 ± 0.072 | +0.009 ± 0.032 | +0.031 ± 0.025 | +0.026 |
| `--geo 1` | 60 s | +0.019 ± 0.014 | +0.010 ± 0.060 | +0.021 ± 0.021 | +0.017 ± 0.020 | +0.028 |

At 10 s there are 8 instances of each kind, at 60 s 5. On uniform instances, the most exact figures, all of them are slightly worse.

**Not done as planned:** no other sizes, nothing at 1 s, one seed instead of five, and the changes were not combined. After no gain at 10 and 60 s, these could not have saved one. `--more 12 --breadth 12,12,3` and `--loose 1` were not run at 60 s, because they were already worse on uniform instances by more than the 0.02 points allowed. The prototype does not have the new temperature of route kicks from ticket 01. Clustered instances alone are too uncertain to rule out a gain there.
