# Try the lower bound's price steps in the heuristic solve

Type: prototype
Status: resolved
Blocked by: none
Map: ../map.md

## Question

Do ticket 18's price steps for whole clusters also help `solve` on clustered cities, its weak spot? It still uses ticket 13's steps.

In the same place: cities that share an x or y make the search for candidates slow (`geo.rs:59`, ticket 18).

## Answer

Decided on 2026-12-23 without the user, who was away:

1. **`solve` keeps ticket 13's price steps.** The cluster steps give much better prices but not reliably better tours: better on some clustered instances at 10 s, worse on others, and no clear gain at 30 and 60 s. They stay in `lower_bound()` only.
2. **The search for candidates skips boxes that only touch the city's own x or y** (`>=` instead of `>` in `geo.rs`), in `solve` as in `lower_bound()`. 50,000 cities on a line are ready to search after 1.5 s instead of 21.6 s, and the candidates are the same.

For the spec: one ascent routine can serve both methods, with the cluster steps switched on for `lower_bound()` only.

## Findings (2026-12-23)

Code: `--weight 0.2` (cluster steps) and `--rawlong 1` (see below) in [prototype-core-search](../prototype-core-search/), both off by default; without them the tours and candidates of two fixed-kick runs are identical to before. Scripts and all runs: `bench/work/t21/` (Git-ignored, not in `results.md`). One run at a time, pinned to one core, variants alternating.

**Two variants.** With cluster steps, route kicks (ticket 15) found only half as many long edges (about 20 instead of 40 on 10,000 clustered cities), because they judge length by priced cost. So a second variant judges it by the plain distance.

Tuning instances, mean % above the best tour seen in any run:

| Instances | Budget | Seeds | Ticket 13's steps | Cluster steps | Cluster steps, plain distance for route kicks |
|---|---|---|---|---|---|
| C10000.11 to .15 | 1 s | 3 | 0.73 | - | 0.75 |
| C10000.11 to .15 | 10 s | 5 | 0.32 | 0.25 | 0.22 |
| C10000.11 to .15 | 30 s | 3 | 0.24 | - | 0.21 |
| C30000.11, C100000.11 and .12 | 10 s | 2 | 0.17 | - | 0.11 |
| Uniform, 10,000 (2) and 100,000 (1) | 10 s | 2 | 0.11 | - | 0.12 |
| Circuit, 10,000 (2) to 80,000 | 10 s | 2 to 5 | 0.19 | - | 0.24 |

Benchmark instances, median % excess:

| Instance | Budget | Seeds | Ticket 13's steps | Cluster steps | Cluster steps, plain distance for route kicks |
|---|---|---|---|---|---|
| C10k.0 | 10 / 60 s | 3 | 0.80 / 0.25 | 0.45 / - | 0.42 / 0.27 |
| C31k.0 | 10 / 60 s | 2 | 0.45 / 0.32 | 0.71 / - | 0.65 / 0.44 |
| C100k.0 | 10 / 60 s | 2 | 1.04 / 0.71 | 1.22 / - | 1.10 / 0.65 |
| pla85900 | 10 / 60 s | 2 | 0.86 / 0.50 | - | 0.86 / 0.47 |
| xmc10150 | 10 s | 3 | 0.29 | 0.34 | 0.47 |

- **No reliable gain on clustered cities.** At 10 s the second variant is better on 7 of 11 clustered instances and worse on 4, by 0.07 points on average, which is within the spread between instances. At 30 s it is better on 3 of 5, at 60 s on 1 of 3.
- **It would endanger the release gate** (ticket 11): xmc10150 and C31k.0 at 10 s, and C31k.0 at 60 s, get worse by more than the gate allows, though with only 2 to 3 seeds. On xmc10150 the second variant also makes 40% fewer local kicks.
- **Why better prices do not help** (probable, not proven): candidates were hardly the problem. Of the best known tours' edges, 5 to 17 of 10,000 are missing from the candidates with ticket 13's steps and 6 to 11 with cluster steps; of about 80 long ones, 0 to 5 and 0 to 3. The search is trapped in a wrong route between clusters (ticket 15), and prices do not change what a tour costs relative to another.
- **Two other settings at 10 s** (C10000.11 to .15, 2 seeds; ticket 13's steps give 0.34 there): steps shrinking to 0.3% as in ticket 18: 0.47. Plain distance for route kicks without cluster steps: 0.31, no clear difference.

**Cities that share an x or y.** Time until the search can start (sparse graph, prices, candidates; budget 10 s, median of 3):

| Cities | Before | After |
|---|---|---|
| 50,000 on a horizontal line | 21.6 s | 1.5 s |
| 50,000 on 900 grid points | 3.25 s | 3.05 s |
| 50,000 on a circle / in two far areas | 2.15 / 2.44 s | 2.14 / 2.43 s |
| V80000.11 / pla85900 (circuits) | 4.54 / 4.84 s | 4.57 / 4.81 s |
| E100000.11 (uniform) | 3.21 s | 3.14 s |

- Only cities along one horizontal or vertical line were badly hit; there the old version used up the whole 10 s budget twice over before the search began.
- Circuits, which share many coordinates, gain nothing measurable. This does not explain why pla85900 trails linkern.

**Found on the way: the 20% limit for prices does not hold.** At a budget of 10 s the ascent took 2.8 s at 100,000 cities and 4.4 s on pla85900. The number of rounds is estimated from the first tree, and later trees take longer (cause not checked). The spec should estimate from a later round. Whether that improves the tours was not tested.

**Checks:** `pathtest` passes with and without cluster steps, and so does the asymmetric part of `selftest`. `selftest` then stops in the two-level list with "undo record too small", as before the change (known, ticket 19).

**Not measured**

- Weights other than 0.2.
- Fixed and free ends (only checked for correctness), matrices and asymmetric instances with cluster steps.
- 1 s on the benchmark instances; xmc10150 at 60 s; LKH and linkern were not run again.
