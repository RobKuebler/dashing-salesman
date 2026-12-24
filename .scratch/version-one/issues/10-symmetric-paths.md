# 10: Symmetric paths

**Spec:** [section 5](../../tsp-solver/spec.md), "Paths". Reasons: design ticket [17](../../tsp-solver/issues/17-endpoint-modes.md).

**What to build:** `solve` works in the three path modes for symmetric instances from 15 cities on, about as well as for round trips.

**Blocked by:** 08, 09

**Status:** resolved

- [x] Fixed start and end, fixed start with free end, and both ends free become round trips with a locked edge, a dummy city, or both, as in the table in section 5.
- [x] No move or kick, route kicks included, removes a locked edge. The random walks of the kicks never pass through the dummy city.
- [x] The dummy city's candidates, its treatment in the price rounds and the greedy start follow section 5.
- [x] Neither the locked edge nor the dummy city appears in the returned order or cost. Paths with both ends free begin at the lower-numbered end.
- [x] Coordinates and matrices both work, and the temporary error for symmetric paths is gone.
- [x] In every path mode, tests check moves and undo against a full recalculation, and the search passes the quality limit from section 11 against dynamic programming.
- [x] Plain round trips are not slower than before: time per kick in fixed-kicks mode stays within measuring noise.

## Comments

**2026-12-24, how it works.** `path.rs` turns a path into a round trip with a locked edge, a dummy city or both, and the search handles those two. All tests from section 11 now run in every endpoint mode. What the way from the end back to the start costs has no influence at all, not even at 1e9 or near the largest number: a test compares the orders.

**Optimum missed on small instances** (6 to 14 cities, 20 kicks per search, `DASHING_SALESMAN_TEST_REPEATS=50`), against dynamic programming. The limit is 1 in 100:

| | Missed | Cases |
|---|---|---|
| Round trip, from 5 cities on | 11 | 9,000 |
| Fixed start and end | 17 | 8,100 |
| Fixed start | 18 | 8,100 |
| Both ends free | 26 | 8,100 |

**Round trips are unchanged.** With fixed kicks, 3,868 runs give exactly the same order as `aa39e64`: six generated instances with 10,000 cities in all three metrics, matrices with up to 1,667 cities, and small instances of every kind.

**Against the prototype** (`9486fc7` with `--path`), without a clock: 10,000 local kicks each, one seed, the first and last city as fixed ends. Generated instances with 10,000 cities. The numbers are this version minus the prototype in % of the cost, with the standard error over the instances:

| | 10 uniform | 20 clustered |
|---|---|---|
| Round trip | -0.02 ± 0.02 | +0.03 ± 0.08 |
| Fixed start and end | +0.02 ± 0.03 | +0.03 ± 0.05 (60 instances) |
| Fixed start | -0.02 ± 0.01 | +0.03 ± 0.07 |
| Both ends free | -0.01 ± 0.02 | +0.06 ± 0.06 |

On the first 20 clustered instances, fixed start and end was 0.15 ± 0.08 behind, so it got 40 more. The clustered ones are `portcgen 10000` with seeds 41 to 60, and 21 to 80 for fixed start and end.

**Decided here, because the spec leaves it open:**

- In the price rounds, the dummy city's price rises by at most 3 steps per round, as if it had 5 edges. This is the prototype's value.
- Without prices, the dummy city has no price of its own. The prototype gave it one, but design ticket 17 found no difference.
- The mean edge that sets the temperature and the limit for long edges leaves out the locked edge. Otherwise a dear way back would make the search accept almost anything.

**2026-12-24, time per kick of round trips.** `aa39e64` against the merge `77e564b`, in turn on one core of an otherwise idle machine, 60,000 kicks, the fastest of three runs, in microseconds. All tours are the same. Runs of the same build differ by up to 4%, so the differences are noise:

| | Before | After | Difference |
|---|---|---|---|
| E10000.11 | 46.35 | 45.98 | -0.8% |
| E10000.12 | 46.97 | 46.59 | -0.8% |
| C10000.11 | 250.79 | 248.97 | -0.7% |
| E10000.11, 3,334 cities as a matrix | 36.44 | 36.38 | -0.2% |
| E10000.12, as a matrix | 34.80 | 35.37 | +1.6% |
| C10000.11, as a matrix | 41.57 | 41.56 | 0.0% |

**Paths against the prototype at equal time.** 10 s each, `portcgen 10000` with seeds 41 to 80, one mode per instance. This version minus the prototype in % of the cost:

| | Instances | Mean difference | Better here |
|---|---|---|---|
| Fixed start and end | 14 | +0.04 ± 0.10 | 7 |
| Fixed start | 13 | +0.04 ± 0.09 | 8 |
| Both ends free | 13 | -0.03 ± 0.06 | 10 |
| All | 40 | +0.02 ± 0.05 | 25 |

Paths at equal time were only compared on clustered cities. Uniform ones follow with the gate in ticket 12.
