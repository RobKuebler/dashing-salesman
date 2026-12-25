# 16: Lower bound for matrices

**Spec:** [section 9](../../tsp-solver/spec.md) and [section 7](../../tsp-solver/spec.md) (assignment). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md), [18](../../tsp-solver/issues/18-large-lower-bound.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `lower_bound()` also works for symmetric and asymmetric matrices in every endpoint mode. The assignment problem and the separate prices for leaving and entering a city, built here, are reused by the asymmetric solve (ticket 17) and the exact solve (tickets 21 and 22).

**Blocked by:** 15

**Status:** resolved

- [x] The sparse graph for matrices follows section 9, and the check of all pairs goes row by row.
- [x] The assignment problem is solved completely, with the shortcuts in section 7. Its value is tested against brute force.
- [x] Asymmetric instances use 1,000 rounds and start from the assignment's prices, or from the equalising prices if one price per city makes the matrix symmetric.
- [x] If the assignment's own value is higher, that is returned.
- [x] The prices for leaving and entering are centred, so that they cannot drift apart.
- [x] Tests on small instances show no bound above the optimum, for symmetric and asymmetric matrices in every endpoint mode, including ties and missing connections at 1e9.
- [x] Time and memory at 10,000 cities are measured for both kinds and noted under `## Comments`.

## Comments

**2026-12-24, built.** Only the measurement at 10,000 cities is open, see the end.

**Where things are,** all in `dashing-salesman/src/`:

- `assignment.rs`: the assignment problem, its prices, and the bound they prove.
- `cheapest_arcs.rs`: the cheapest edges out of and into each city, with prices. Ties are broken in an order that looks random but is the same on every run.
- `city_prices.rs`: the sparse graph and the price rounds can have separate prices for leaving and entering. `center` keeps the two kinds from drifting apart.
- `matrix_lower_bound.rs`: the first prices, the sparse graph and the check row by row.
- `lower_bound.rs`: the rounds, the clusters and the step from a tree to a bound are shared with coordinates (`Check`). 42 bounds of coordinate instances are the same as before, down to the last bit.

**Where this differs from section 9.** The bounds are valid in any case, only their quality is concerned:

- **The first step is not the mean edge** but the smaller one of two numbers: the mean edge, and how much dearer the fifth cheapest edge of a city is than the cheapest. The prototype did the second for matrices, so the measurements in design ticket 18 belong to that. Tried on 52 matrices of 300 cities, as round trips and paths: with a large share per city in the costs, the mean edge alone mostly gave bounds 2 to 64% lower, not counting the shares themselves. On round trips with missing connections between clusters, they were 16 to 24% lower. Elsewhere it hardly mattered. The spec should say so.
- **The 8 cheapest edges are chosen with the first prices,** not by plain cost. Otherwise they all lead to the few cities that are cheap for everybody.
- **Symmetric matrices, and those that one price per city makes symmetric,** start with what every tour pays at each city already taken out. A service time of 1,000,000 per city would otherwise need far too many rounds. For the second kind, the graph also gets both directions of each edge. Without that, one clustered instance ended 4% lower, because the rounds made use of missing edges.
- **One more tree:** the bound of the first prices is calculated too, because the edges to other parts need that tree anyway.

**The assignment's own value** only bounds round trips. For paths, the tree with the assignment's prices is never below what these prices prove. If one price per city makes the matrix symmetric, the assignment is not calculated, as in the spec.

**Tests:** no bound is above the optimum for all kinds of matrices in every endpoint mode, also with costs of very different sizes, beyond 2^53 and as large as allowed. With `DASHING_SALESMAN_TEST_REPEATS=40` that holds too. No bound is below the tree without prices or the assignment by brute force. Bounds of 300 and 400 cities are at most 3% below a good tour.

**To measure on an idle machine,** about 3 GB of free memory needed. The wheel first:

```bash
uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

Then symmetric, asymmetric and with service times, for uniform and clustered cities. From the root of the repository:

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/matrix_time_and_memory.py .scratch/tsp-solver/bench/work/inst/{E10k.0,C10k.0}.tsp
```

The prototype took 2.5 and 3.6 s for the symmetric ones, and 16 s for C10k.0 as an asymmetric one. The full check without prices comes on top here. The docstrings of `lower_bound` give no time for matrices yet, so add it there afterwards.

**2026-12-24, clusters far apart.** Bounds of symmetric matrices with 2 to 5 clusters were up to 25% too low, because prices of single cities ran away. The steps of whole clusters overshoot now and then, and for a round or two the tree has up to 208 edges between two clusters instead of 1 or 2. A city where many of these meet got a price that the shrinking steps of all later rounds could not take back. A price now rises as if its city had at most 8 edges. Gaps to a tour from 300 kicks: 201 cities in 3 clusters 11.2 → 1.8%, 600 in 2 clusters 19.1 → 1.9%, 1,001 in 5 clusters 25.4 → 0.9%. Uniform matrices keep their bounds. Asymmetric matrices, also those with service times, have no such limit. With service times, limits from 5 to 8 moved the bounds of clustered ones by anything from 0.8% down to 4.2% up. Without, a limit changed next to nothing (at most 0.03%).

**2026-12-24, decided by the user:** the limit is built in, as a new rule in section 9 of the spec. The running time has not been measured with it. The commands above, under "To measure on an idle machine", cover it.

**2026-12-24, found in review: the limit of 8 edges made other bounds far too low.** If one city is cheap to reach from everywhere, nearly all cities have an edge to it in the first trees, and its price has to rise a lot. With the limit it could not rise fast enough. The new rule lets the number of edges that counts double from tree to tree, and the first tree counts in full, because no cluster has moved before it. Overshooting only lasts a round or two, so it still counts little. Bounds against those without any limit, round trips:

| Symmetric matrix | Limit 8 | New rule |
|---|---|---|
| 600 cities, city 0 costs 1, all others 1,000 | -66.9% | 0.0% |
| 400 uniform cities and a dummy city | -39.9% | 0.0% |
| 400 cities in 3 clusters and a dummy city | -23.8% | 0.0% |
| 201 cities in 3 clusters | +9.2% | +10.2% |
| 600 cities in 2 clusters | +16.8% | +18.0% |
| 500 cities in 5 clusters | +6.2% | +6.2% |
| 300 cities in 3 clusters, half the connections missing | +4.9% | +5.6% |

Uniform cities and 10 or 20 clusters are at worst 0.022% lower than without a limit. Doubling from the first tree on, and growing four times instead of twice, were tried too. The first lost up to 2.7% with a dummy city, the second gained slightly less on clusters.

- **Decided by the user on 2026-12-24:** the new rule in section 9 of the spec replaces the one decided above.
- **Open: cheap cities are still a weak spot,** and were before the limit too. The bound is valid, but can be far too low:
  - 300 uniform cities and a dummy city: 7.1% gap to a good path (59.1% with the limit of 8). For 200 cities in 5 clusters and a dummy city, the gap is 195%. The path modes do not have this problem.
  - 3 cities that cost 1 to 201 to reach, and 297 that cost 1,000 to 1,200 from each other: about 62,700, and 30,777 without any limit. Every tour costs at least 294,000.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `matrix-lower-bound`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). At 10,000 cities, uniform and clustered: symmetric 3.4 and 4.9 s, asymmetric 12.1 and 17.2 s, with service times 25.9 and 36.1 s. The process peaks at 826 to 833 MB, of which 820 MB are in use before the call. The README and the docstrings give these times.
