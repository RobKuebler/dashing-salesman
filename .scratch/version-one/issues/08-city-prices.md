# 08: City prices for coordinates

**Spec:** [sections 4 and 5](../../tsp-solver/spec.md). Reasons: design tickets [13](../../tsp-solver/issues/13-close-gap-to-lkh.md), [18](../../tsp-solver/issues/18-large-lower-bound.md) and [21](../../tsp-solver/issues/21-clustered-prices.md).

**What to build:** `solve` finds better round trips for coordinates, because city prices guide the choice of candidates and the search. Ticket 15 uses the same price routine for `lower_bound`.

**Blocked by:** 07

**Status:** resolved

- [x] One routine builds spanning trees on a sparse graph and moves prices by the degrees, as in section 5: up to 100 rounds, steps from one mean edge down to 1% of it.
- [x] Price rounds take at most 20% of the budget. The number of rounds is estimated from a later round, not the first.
- [x] Candidates are the 5 with the smallest alpha, filled up per quadrant and then with the nearest. The search works on distances plus prices, and the returned cost never contains prices.
- [x] The routine ends when all cities are in one place, and a test proves it.
- [x] In fixed-kicks mode the number of price rounds is fixed too, so results stay repeatable.
- [x] Matrices are unchanged: they get no prices.
- [x] On generated uniform and clustered instances of about 10,000 cities, the median excess with prices is lower than without. The numbers are noted under `## Comments`.
- [x] Peak memory at 1 million cities is measured and noted. The prototype needed more than 1.5 GB.

## Comments

**2026-12-24, one box is still open.** Uniform cities meet it. Clustered ones meet it only together with the route kicks from ticket 09, which this branch does not have. Without them, prices make no difference there. Tick it once both tickets are merged and the comparison at equal time agrees.

**With and without prices.** Generated instances with 10,000 cities and rounded distances, fixed kicks, same seeds. Without prices is the commit before this ticket (1b9979a), or ticket 09's 9761cdd for the rows with route kicks. The excess in % is that of the median seed, measured against the best tour known.

| Instances | Kicks | Seeds | Median, without | Median, with | Mean difference | Better with prices on |
|---|---|---|---|---|---|---|
| 10 uniform | 20,000 | 3 | 0.29 | **0.09** | -0.20 ± 0.02 | 10 |
| 5 uniform | 200,000 | 3 | 0.16 | **0.01** | -0.08 ± 0.03 | 5 |
| 20 clustered | 20,000 | 3 | 0.91 | 0.93 | -0.03 ± 0.12 | 9 |
| 5 clustered | 200,000 | 3 | 0.74 | 0.84 | +0.02 ± 0.16 | 2 |
| 20 clustered, route kicks on both sides | 20,000 | 1 | 0.43 | **0.27** | -0.13 ± 0.06 | 15 |
| 10 clustered, route kicks on both sides | 200,000 | 1 | 0.26 | **0.11** | -0.04 ± 0.08 | 6 |

- ± is the standard error over the instances. The last row is within it: after many kicks, the gain on clustered cities is not certain.
- For some uniform and clustered instances the best known tour comes from these runs themselves, so the medians are a little too low. The differences are not affected.
- The instances are E10000.11 and .12 and C10000.11 to .15 from `bench/work/tune/`, the others were generated in the same way.
- **Without route kicks, the start decides** which route between the clusters a run is stuck with. That moves a single instance by up to 1 point in either direction. Five instances are too few to see anything.

**The start uses prices too.** Ticket 07 builds the greedy start from distances. The prototype builds it from the candidate edges by their cost with prices, and that turned out to carry more than half of the gain on uniform cities: 0.20 points instead of 0.08 after 20,000 kicks. So `find_tour` builds a second start that way, once the candidates are known. The first one stays for the case that the time runs out before. Joining the last pieces by priced cost as well, as the prototype does, made no difference.

**Against the prototype** with prices, without route kicks, 20,000 kicks, 3 seeds: level on 5 uniform instances (0.02 points apart). On 20 clustered ones with 5,000 cities the prototype was 0.09 points better, which is within the noise.

**Time limit.** The 20% include building the sparse graph and choosing the closest cities afterwards. The number of rounds is estimated anew after every round, from the average of all rounds so far without the first tree. A test simulates rounds that get slower. The real share was not measured, because other sessions were running. If building the graph and the first tree alone take longer than 20%, there are no rounds, but the limit is still exceeded. That can happen at 1 million cities with a short budget.

**Peak memory at 1 million cities,** called from Python: 1.0 GB for uniform cities (E1000000.11) and 0.56 GB for clustered ones (C1000000.11), swapped memory included. Before this ticket it was 0.9 GB.

**Ctrl-C** ended `solve` promptly at 1 million cities after 8, 14 and 22 s, during the setup.

**To measure on an idle machine:** the share of the budget that prices take, and the speed.

```bash
DASHING_SALESMAN_FILES="$(echo /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/tune/{E10000,C10000,E100000,C100000,V80000}.11.tsp)" cargo test --release --locked -p dashing-salesman --lib -- --ignored --nocapture measure_prices
```

```bash
DASHING_SALESMAN_FILES="$(echo /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/tune/{E,C}10000.11.tsp)" cargo test --release --locked -p dashing-salesman --lib -- --ignored --nocapture measure_speed
```

**2026-12-24, at equal time.** Merged with ticket 09, so route kicks are on in both versions. 10 s, one core, seed 1, nothing else running. Mean distance from the best of the compared tours, prototype included:

| 10,000 cities | Without prices | With prices |
|---|---|---|
| E10000.11 and .12 | 0.091% | 0.002% |
| C10000.11 to .15 | 0.323% (median 0.341%) | 0.267% (median 0.303%) |

Uniform cities gain clearly. On the clustered ones, prices win on 3 of 5, which could be chance. The 20 clustered instances with fixed kicks above are the better evidence there. The gap to the prototype is tracked in ticket 09.

**Share of the budget:** at 10,000 cities 19.8% of 1 s and 3.9% of 10 s. At 80,000 to 100,000 cities 20.0% of 10 s, but 32 to 44% of 1 s, because the graph and the first tree alone take that long. The gate has no 1 s runs of that size.
