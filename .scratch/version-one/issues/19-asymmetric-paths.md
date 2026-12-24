# 19: Asymmetric paths

**Spec:** [section 7](../../tsp-solver/spec.md), "Paths". Reasons: design tickets [17](../../tsp-solver/issues/17-endpoint-modes.md) and [26](../../tsp-solver/issues/26-mix-endpoint-modes.md).

**What to build:** `solve` works on asymmetric matrices in the three path modes. With this, it covers every kind of instance.

**Blocked by:** 10, 18

**Status:** resolved

- [x] The search without reversals uses the changed matrices in section 7 and no locks.
- [x] The search with reversals uses the locked edge and dummy city from ticket 10, with a direction on the lock, and keeps the per-city share of the direction differences.
- [x] The bounds behind the choice between both searches are calculated on the changed matrix.
- [x] Still only one matrix is held, rewritten in place.
- [x] Paths keep their direction: with a fixed start and end, the returned order runs from start to end.
- [x] Neither the dummy city nor a changed cost appears in the returned order or cost.
- [x] In every path mode, tests check moves and undo against a full recalculation, and the quality limit from section 11 holds.
- [x] The temporary error from ticket 03 is gone completely.

## Comments

**2026-12-24, built.** Nothing is left to measure here. The gate in ticket 20 covers the path modes of code253 and stilt1000.20.

**Where things are,** all in `dashing-salesman/src/`:

- `asymmetric.rs`: `find_asymmetric_order` solves all endpoint modes. `Ends` says how a path becomes a round trip: `working_copy` adds the dummy city, `Ends::merged` makes one city of the start and the end for the search without reversals, and `open` and `open_merged` lead back to the path.
- `asymmetric.rs`: `AveragedArcs<PATH>` has the locked edge and the dummy city itself instead of using `Path` from `path.rs`. The arcs of the dummy city are in the matrix, because prices change what they cost.
- `search.rs`: `goes_backwards` says in which direction a tour counts. A locked edge gives the direction, and otherwise the cheaper one counts, as before.

A fixed start with a free end is a path to the dummy city. Merging the two gives exactly the matrix in section 7, where the way back into the start costs nothing.

**Where this differs from section 7. The spec should say so:**

- **If one price per city makes the matrix symmetric, the prices go to the edges of the dummy city.** What each city adds cancels out everywhere except at the ends. So the prices that make the matrix symmetric are added first, and the edges to the dummy city hold what is left. With both ends free, there are two dummy cities with a locked edge between them, one before the start and one after the end, because beginning and ending in a city cost different amounts. When the direction differences only counted as such, the search missed 59 of 180 optima with free ends and 5 with a fixed start (6 to 14 cities, 20 kicks). Now it misses none.
- **Arcs that no path can use** (into the start, out of the end) get the cost of their way back in the matrix for the search with reversals. Otherwise a huge cost there would distort the mean of both directions.

**Needs a decision: the 7% rule fails for paths between clusters.** With a fixed start and end in different clusters, the bounds are only 1 to 5% apart, so only the search without reversals runs, and it often gets trapped in a wrong route between the clusters. Trying both anyway, with a temporary change, solved it. 100 cities in 5 clusters, 1,000 kicks, 5 instances with 6 seeds each, above the lower bound:

| | Largest | More than 1% |
|---|---|---|
| By the rule | 63% | 14 of 30 |
| Always both | 0.34% | 0 of 30 |

The rule is built as in the spec. Ticket 18 found the same for clusters with service times. In the other path modes and with both ends in one cluster, clusters ended within 0.4%. The test `paths_come_close_to_the_lower_bound` therefore has a very loose limit for this one case.

**Known weak spot:** if skipping cities forwards costs nothing extra, as on a one-way circle where each step costs the same, a path with free ends and an extra cost per city can end slightly above the optimum. The assignment problem then has several best prices, and may return some that make all forward arcs look equally good.

**Arcs that no path can use can hide a symmetry.** Whether one price per city makes the matrix symmetric is checked on the original matrix, as section 7 says for the choice. If only the arcs into the start or out of the end break that, for example because the user set them to 1e9 one by one, the bounds decide instead. The path stays valid and good, but it can meet the weak spot between clusters above, although a symmetric search would solve it easily. Fixing this needs a check in `equalizing_prices` that leaves out those arcs and does not compare every city with city 0.

**Service times in clusters:** the same weak spot as for round trips, left to ticket 27.

**Memory, found while testing the box "only one matrix":** greedy edge matching kept room for all other cities at every city, although it only needs a few at a time. `solve` on an asymmetric matrix then held about 4.4 matrices instead of 1, so more than 3 GB at 10,000 cities by calculation, besides the `Instance`. Only instances that never try the search with reversals had no such problem. Symmetric matrices go through the same function, but were not counted. Fixed in `Lookups::look_up`, without any change to the results. The new test `the_search_holds_one_matrix` counts what the whole search allocates: now 1.1 to 1.2 matrices with 300 to 600 cities. **Memory of `solve` on matrices measured before this fix no longer counts.**

**The glossary** says that the dummy city costs nothing to travel to or from. That stays true for what a path costs, but in the search its edges hold prices, and there can be two dummy cities.

**Optimum missed on small instances** (6 to 14 cities), against dynamic programming:

| | Random costs, 216 cases | Service times, 180 | Nearly symmetric, 180 | Clusters, 180 |
|---|---|---|---|---|
| Fixed start and end | 0 | 0 | 1 | 0 |
| Fixed start | 1 | 0 | 0 | 1 |
| Both ends free | 0 | 0 | 2 | 2 |

**Checked:** symmetric instances in all endpoint modes and asymmetric round trips return the same results as `fb9c7d0` with fixed kicks, to the last bit: 8,370 results with up to 1,500 cities, half of them from greedy edge matching. Checked again after merging `main` at `0806989`.

**Built test first or not:** the prices at the ends (a dear start), the memory fix and the two dummy cities for service times came after a failing test. The first version of the rest, so the lock's direction, the merged city and the candidates for two dummy cities, was written together with its tests. For those, each behaviour was broken on purpose afterwards to see a test fail.
