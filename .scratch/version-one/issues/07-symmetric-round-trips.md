# 07: Symmetric round trips from 15 cities

**Spec:** [sections 4 and 5](../../tsp-solver/spec.md), without city prices, route kicks and paths. Reasons: design tickets [07](../../tsp-solver/issues/07-core-search.md) and [09](../../tsp-solver/issues/09-tour-structure.md).

**What to build:** `solve` finds very good round trips for symmetric instances of any size within the time budget, for coordinates and for matrices. This is the first complete heuristic solve. Tickets 08 to 10 improve and extend it.

**Blocked by:** 06

**Status:** resolved

- [x] The solve runs through candidate set, greedy start, local search and local kicks as in section 5. Without prices, the coordinate candidates are 2 per quadrant, filled up with the nearest.
- [x] Matrix candidates come from the spread-out selection.
- [x] The search uses the tour only through the small interface in section 4: `next`, `prev`, positions, the city at a position, applying a whole move, and undo.
- [x] The kind of instance is resolved at compile time, so plain symmetric round trips never pay for features added later.
- [x] Cities given as coordinates are renumbered along a Hilbert curve internally. Results use the user's numbers.
- [x] The solve keeps to the time budget. If the budget is too short for the starting tour, it finishes and returns that tour.
- [x] The internal fixed-kicks mode gives the same result twice for the same seed.
- [x] Tests check every move and undo against a full recalculation.
- [x] The search, called directly on instances small enough for dynamic programming, passes the quality limit in section 11 ("Search quality on small instances").
- [x] The special cases from section 11 end properly, including all cities in one place.
- [x] Symmetric round trips from 15 cities on no longer raise the temporary error. Ctrl-C works during setup and search.

## Comments

**2026-12-24, search quality.** Called directly with 20 kicks, the search missed the optimum in 5 of 7,500 cases with 5 to 14 cities, and the worst tour was 2.3% too long. The test uses this as its basis, so the general allowance of 1 miss in 100 decides.

**Against the prototype,** with the same settings (no prices, no route kicks) and 200,000 kicks each. Costs in millions, on the generated tuning instances:

| Instance | Seeds | Here | Prototype |
|---|---|---|---|
| E3000.11 | 3 | 39.71 | 39.71 |
| E10000.11 | 3 | 72.17 | 72.14 |
| C3000.12 | 3 | 19.42 | 19.34 |
| C10000.11 to .15 | 1 | 33.67, 34.39, 33.63, 33.68, 33.45 | 33.36, 34.55, 33.84, 33.57, 33.63 |

Uniform cities are level. On clustered ones the winner depends on the instance, not the seed: the search stays on the route between clusters that its starting tour took. Route kicks (ticket 09) are meant for that.

**Speed against the prototype,** one core, 10,000 cities with rounded distances, seed 1, same settings. Nothing else was running. One run each:

| Instance | Kicks per second, here | Prototype | Cost after 10 s, here | Prototype |
|---|---|---|---|---|
| E10000.11 | 17,719 | 16,813 | 72,159,868 | 72,130,137 |
| C10000.11 | 11,180 | 11,019 | 33,692,452 | 33,352,077 |

Setup and the first local search take 0.05 s. C10000.11 is the clustered instance on which the starting route decides, see above.

**To measure again,** there are two ignored tests that work on TSPLIB files, for example the tuning instances in the Git-ignored `bench/work/tune/` of the main checkout. The first one takes about a minute and needs an idle machine. It prints kicks per second, and the cost after 10 s. The second one compares costs after a fixed number of kicks:

```bash
DASHING_SALESMAN_FILES="$(echo /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/tune/{E,C}10000.11.tsp)" cargo test --release --locked -p dashing-salesman --lib -- --ignored --nocapture measure_speed
```

```bash
DASHING_SALESMAN_FILES="$(echo /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/tune/{E,C}3000.12.tsp)" cargo test --release --locked -p dashing-salesman --lib -- --ignored --nocapture measure_cost
```

**Peak memory at 1 million cities:** 0.9 GB, called from Python.

**Where this differs from the spec**

- **Mean edge:** the tolerance on gains and the temperature use the mean edge of the current tour, not of the starting tour. Otherwise a greedy start with a missing connection at 1e9 makes the search ignore all ordinary gains and accept anything.
- **Order of the setup:** the starting tour comes before the candidate set. If the time runs out while candidates are being chosen, `solve` returns the starting tour instead of running over further.

**Known limit:** with thousands of cities stacked on a few places, all candidates of a city can be duplicates in its own place or the same few cities elsewhere. The search then cannot leave the starting tour. 10,000 cities on 9 places ended at 108.3 instead of 94.1.
