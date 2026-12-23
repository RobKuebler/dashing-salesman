# Set the speed targets

Type: grilling
Status: resolved
Blocked by: 06, 07, 13
Map: ../map.md

## Question

Which measurable targets define "extremely fast": which instances, time budgets, rivals and margins?

Direction from the user (2026-12-22): win from 5,000 to 100,000 cities given as coordinates; match fast-tsp below that.

From ticket 06: use its table as the bar. Which rival leads depends on the budget: linkern when time is short, LKH with large-instance settings otherwise. So decide whether the target is the better of the two at each budget, or one of them.

From ticket 07: the first prototype is about level with linkern up to about 18,500 cities, except on xmc10150, and behind LKH at most budgets from 10 s. Targets wait for ticket 13, so that they are not set too low.

From ticket 13: use its table, solver `proto-price`, as the current state. fast-tsp is ahead on xmc10150 at every budget measured. Clustered instances of 10,000 cities are still far behind LKH; ticket 15 looks into that, so decide whether their target waits for it.

From ticket 09: the array implementation is faster now, so the prototype's rows in `bench/results.md` are out of date and targets based on them would be too low. Rerun the coordinate instances with the current prototype first (about 30 minutes). Quick check at 60 s, two seeds: about 0.47% on pla85900, 0.23% on E100k.0, 0.70% on C100k.0.

## Answer

Decided with the user on 2026-12-23. Two levels: the **gate** must be passed before version one is released; the **goal** is what we aim for and does not block a release. The gate only contains results the prototype has already shown.

**Scope:** heuristic solves of instances given as coordinates, on one core: round trips, plus a small check of the path modes. Asymmetric instances have their own target in ticket 14, exact solve in ticket 16 and `lower_bound()` in ticket 18. Full matrices and 1 million cities get no target.

**Instances and budgets:** 1, 10 and 60 s on pcb3038, fnl4461, xmc10150, E10k.0, C10k.0 and d18512; 10 and 60 s on E31k.0, C31k.0, pla85900, E100k.0 and C100k.0.

**"The prototype"** means solver `proto-array` in `bench/bench.py`, built from `prototype-core-search/` as of commit `d1d3fbe`. Later changes to that folder do not move the bar.

**Gate**, comparing median excess (see `GLOSSARY.md`) over five seeds:

1. **No worse than the prototype**, on every instance and budget: at most 0.10 percentage points or 25% above the prototype's excess, whichever is larger.
2. **Level with linkern, and with fast-tsp where it runs:** at most 0.10 points above the rival. pla85900 is exempt; xmc10150 is exempt against fast-tsp only. This is also what "matching fast-tsp" below 5,000 cities means.
3. A miss is repeated once with ten new seeds for both sides. Only a second miss counts.
4. **Path modes** (added on 2026-12-23 with ticket 17): rules 1 and 3 also hold for fixed start and end, fixed start, and both ends free, on E10k.0 and C10k.0 at 1 and 10 s. The start is the first city of the file and the end the last. Excess is measured against the best path of all runs in the check, since no best known path exists. Here "the prototype" is the first commit that contains ticket 17's code, not `d1d3fbe`; to be filled in once it exists. No rival is needed. This adds about 11 minutes.

**Goal:** a median no higher than LKH's (large-instance settings) at 10 and 60 s on every instance, and than the best rival's on pla85900 and xmc10150 at every budget. No tolerance.

**How to check:** `bench/bench.py`, on demand before a release, never automatically. The prototype, the rivals and the new version all run on the same machine, so the prototype has to stay buildable from that commit until version one passes. Stored numbers from another day or machine are not a substitute. A full gate check takes a bit over 3.5 hours plus repeats, without LKH. `bench.py` cannot do this yet: it skips runs already in `results.jsonl`, uses 2 to 3 seeds, and has neither the repeat nor the comparison. The spec must list that as work to do.

The spec and any published benchmark must state both exemptions openly and by how much we trail: pla85900 against linkern (0.54 points at 10 s, 0.27 at 60 s), and xmc10150 against fast-tsp (0.09 at 1 and 10 s, 0.01 at 60 s).

**Why linkern and fast-tsp, not LKH:** no prototype has reached LKH at 10 and 60 s on the smaller instances, and deeper moves and merging tours did not close the gap (ticket 13). linkern is built for the same job; fast-tsp is what a Python user would otherwise install. linkern is weak on clustered cities, so rule 1 is what keeps our lead there.

## Findings (2026-12-23)

Prototype with the faster array from ticket 09, solver `proto-array` in [results.md](../bench/results.md). Median % excess; 3 seeds, but 2 for the prototype from 31,623 cities and for the rivals on E31k.0 and C31k.0:

| Instance | Budget | Prototype | linkern | LKH | fast-tsp |
|---|---|---|---|---|---|
| pcb3038 | 1 / 10 / 60 s | 0.31 / 0.09 / 0.01 | 0.27 / 0.07 / 0.02 | 0.09 / 0.01 / 0.00 | 0.28 / 0.07 / 0.00 |
| fnl4461 | 1 / 10 / 60 s | 0.15 / 0.09 / 0.04 | 0.21 / 0.10 / 0.07 | 0.05 / 0.01 / 0.00 | 0.37 / 0.06 / 0.05 |
| xmc10150 | 1 / 10 / 60 s | 0.69 / 0.26 / 0.11 | 0.67 / 0.37 / 0.27 | 1.63 / 0.10 / 0.05 | 0.61 / 0.17 / 0.10 |
| E10k.0 | 1 / 10 / 60 s | 0.36 / 0.20 / 0.09 | 0.49 / 0.23 / 0.14 | 1.29 / 0.09 / 0.02 | - |
| C10k.0 | 1 / 10 / 60 s | 0.80 / 0.81 / 0.25 | 2.19 / 1.37 / 1.26 | 8.44 / 0.48 / 0.13 | - |
| d18512 | 1 / 10 / 60 s | 0.38 / 0.16 / 0.08 | 0.52 / 0.18 / 0.11 | no tour / 0.13 / 0.06 | 1.40 / 0.41 / 0.09 |
| E31k.0 | 10 / 60 s | 0.26 / 0.17 | 0.28 / 0.16 | 0.21 / 0.12 | - |
| C31k.0 | 10 / 60 s | 0.50 / 0.37 | 1.34 / 0.90 | 1.25 / 0.31 | - |
| pla85900 | 10 / 60 s | 0.88 / 0.49 | 0.34 / 0.22 | 1.40 / 0.22 | - |
| E100k.0 | 10 / 60 s | 0.44 / 0.23 | 0.56 / 0.26 | 1.01 / 0.21 | - |
| C100k.0 | 10 / 60 s | 1.06 / 0.60 | 2.25 / 1.34 | 6.11 / 1.04 | - |

- On these medians the prototype passes the rival rule everywhere it applies.
- **Tolerances come from a simulation** with the spread seen between runs. With five seeds, 0.05 points and no repeat, an unchanged prototype would miss the rival rule somewhere about 87% of the time. With the rules above, false alarms are close to 0% for the rival rule and about 12% for the prototype rule, and a version with 25% more excess everywhere is caught about 96% of the time. The spreads come from 2 to 6 runs each and a normal distribution was assumed, so these are rough.
- **Limit of the 0.10 floor:** where the excess is already low, it hides large relative losses. E10k.0 at 60 s could go from 0.09 to 0.19, behind linkern's 0.14, and still pass.

Caveats:

- The rival rows, except on E31k.0 and C31k.0, are from the day before. Two linkern runs repeated as a control (10 s, seed 1) gave 0.59 on E100k.0 and 0.19 on d18512, about 0.03 and 0.01 points worse than the medians above.
- E31k.0 and C31k.0 are new in the benchmark. Their reference tours are LKH's best known ones, from the same page as the other E and C instances.
- No instance lies between 4,461 and 10,000 cities. rl5915, rl5934 and pla7397 are already in the downloaded TSPLIB archive (`bench/work/big`) if that range causes trouble.
