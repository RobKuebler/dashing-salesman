# 17: Asymmetric round trips without reversals

**Spec:** [section 7](../../tsp-solver/spec.md). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `solve` works for round trips on asymmetric matrices from 15 cities on, using the search that never reverses a stretch. The matrix is never converted to a symmetric one.

**Blocked by:** 16

**Status:** resolved

- [x] Prices come from the assignment problem and then up to 300 rounds with 1-trees, at most 20% of the budget. They count only if the tree is still better after adding the arcs that became cheap.
- [x] Candidates are the 8 cheapest arcs out of and into each city, by cost plus prices, with ties broken at random.
- [x] The search exchanges 3 or 5 edges, and kicks swap two neighbouring stretches, with the settings in section 7.
- [x] The array, the kick-and-undo loop and the time budget are shared with the symmetric search.
- [x] A budget shorter than the setup is overrun, and a valid tour is returned.
- [x] Fixed-kicks mode gives the same result twice.
- [x] Tests check every move and undo against a full recalculation, and the search passes the quality limit from section 11 against dynamic programming.
- [x] Asymmetric round trips no longer raise the temporary error. Asymmetric paths still do until ticket 19.
- [x] Symmetric instances do not get slower: time per kick in fixed-kicks mode stays within measuring noise.

## Comments

**2026-12-24, built.** Only the time per kick on symmetric instances is still to be measured, see the end.

**Where things are,** all in `dashing-salesman/src/`:

- `asymmetric.rs`: `find_round_trip` does everything from the matrix to the tour. `GuidingPrices` holds the prices with the 8 cheapest arcs, and `PricedArcs` the matrix with the prices added in place. That matrix is the only copy.
- `search.rs`: `Search` serves both kinds. Where they differ, it asks `C::SYMMETRIC`, which is known at compile time: `extend_one_way` finds the moves without reversals, `swap_stretches` kicks.
- `city_prices.rs`: `best_prices_from` runs the price rounds for both kinds.

**Where this differs from section 7: the unit of the temperature has an exception.** It is how much dearer the fifth candidate is than the first, as in the spec, unless that is more than 30 mean edges of the 1-tree. Then the mean edge takes its place. If most cities have few connections, their fifth candidate is a missing one at 1e9, and the search would accept everything. On tiny instances of that kind, it missed the optimum in 11 of 200 cases by the spec's rule and in none with the mean edge. On 200 cities without missing connections, the detour was 2 mean edges at most, and on small ones with many costs of 0 about 20. The spec should say so.

**One change to the lower bound of matrices:** the first price round no longer goes by a mean edge that is only a rounding error. That happened if the cheapest tree costs nothing. `SparseGraph::first_step` has the rule for both.

**Settings of the tests:** the comparison with dynamic programming gives asymmetric instances 300 kicks instead of 20, because these kicks change less. With `DASHING_SALESMAN_TEST_REPEATS=50`, 2 of 1,500 round trips then missed the optimum, by at most 0.9%.

**Known weak spots,** seen while trying things out:

- With 200 cities that have about 3 connections each, the tour sometimes keeps a missing connection, even after 20,000 kicks.
- Clusters can trap the search in a wrong route between them. After 3,000 kicks at 200 cities, up to 1.4% above the lower bound.

**Memory:** `solve` holds one copy of the matrix. From Python, the `Instance` holds another one besides the NumPy array. At 10,000 cities, these are 0.8 GB each. Ticket 18 has the box for that.

**Hidden symmetric matrices** also go through this search until ticket 18 sends them elsewhere.

**Checked:** on symmetric instances, searches with fixed kicks return the same tours as before, to the last bit of their costs. So do greedy edge matching and the lower bounds on all kinds, with one exception: three bounds of asymmetric paths rose from 0 to 1, because of the change above. That was 14,408 results on up to 10,000 cities, also with two threads.

**To measure on an idle machine.** From the root of the repository, with the instances in `.scratch/tsp-solver/bench/work/`:

```bash
.scratch/tsp-solver/bench/time_per_kick.sh 86d40e7 e89baec .scratch/tsp-solver/bench/work/time-per-kick .scratch/tsp-solver/bench/work/tune/{E10000.11,E10000.12,C10000.11}.tsp
```

It compares the commit before this ticket with the one after, as coordinates and as matrices, and prints the difference in percent. The script was tried in a debug build on 60 cities only. What could cost time is little: a move can hold five edges instead of four.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `time-per-kick`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet. It compares with the version under test instead of `e89baec`, so it also covers the tickets after this one.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). Time per kick on symmetric instances against `86d40e7`: -0.4 to -3.9% on coordinates and matrices, with the same tours. So nothing got slower.
