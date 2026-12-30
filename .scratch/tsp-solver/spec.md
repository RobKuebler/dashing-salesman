# Spec: dashing-salesman, version one

A traveling salesman solver written in Rust and used from Python, licensed MIT OR Apache-2.0. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

- Words such as *instance*, *endpoint mode*, *excess* and *gap* are used as defined in [GLOSSARY.md](../../GLOSSARY.md).
- Every decision comes from a ticket, given in brackets. The ticket holds the reasons and the measurements. Where tickets disagree, this spec has the final state.
- Points that no ticket decides are listed in [section 13](#13-filled-in-while-writing-this-spec).
- The prototypes show how things work, but are throwaway code. Rewrite, don't copy. Never copy code from LKH or Concorde: their licences forbid it.

## 1. Scope

**Sizes**

| Input | Tuned for | Beyond that |
|---|---|---|
| Coordinates | 5,000 to 100,000 cities | works to about 1 million, without a speed target |
| Matrix, symmetric or asymmetric | up to 10,000 cities | no hard limit, memory decides (0.8 GB at 10,000, 3.2 GB at 20,000) |
| Exact solve | about 150 cities symmetric, 80 asymmetric | returns the best tour, a lower bound and the gap |

**In version one:** round trips and three kinds of path, a default heuristic solve, an exact solve, lower bounds, six named heuristics.

**Not in version one**

- Metrics other than the three in section 3. Users calculate a matrix instead.
- Several cores for matrices, for `solve_exact`, `lower_bound` and the named heuristics.
- Passing a tour to `solve` or `solve_exact`, progress callbacks, logging, custom city labels (ticket 10).
- Linear programming, time windows, several vehicles, the convex hull heuristic, two-level lists and splay trees.

## 2. Packages

(tickets 04, 23)

- `dashing-salesman`: pure Rust, published on crates.io. Holds everything except the Python binding.
- `dashing-salesman-python`: thin binding with PyO3 and rust-numpy, not published on crates.io.
- On PyPI the package is `dashing-salesman`, the import is `dashing_salesman`. Nothing is reserved until the first publish.
- At least Rust 1.85, Python 3.11, PyO3 0.30.1, rust-numpy 0.30.0, maturin 1.16.
- **Wheels:** `cp311-abi3` and `cp315-abi3.abi3t` for Linux x86-64, Linux ARM64, macOS ARM64 and Windows x86-64, plus a source distribution. Published from GitHub Actions with PyPI trusted publishing.
- **Portable builds only,** never `target-cpu=native`. Release profile: `opt-level = 3`, fat LTO, one codegen unit.

**Test this first,** because the wheel plan depends on it and nothing was compiled: rust-numpy with `abi3`, Ctrl-C handling, and whether older pip versions accept `abi3t` wheels.

## 3. Python API

(ticket 10)

```python
import dashing_salesman as ds

inst = ds.Instance.from_coordinates(xy, metric="euclidean", path=False, start=None, end=None)
inst = ds.Instance.from_matrix(costs, path=False, start=None, end=None)
inst.symmetric

r = inst.solve(time_budget=10, seed=0, threads=None)
r.order, r.cost

e = inst.solve_exact(time_budget=None)
e.order, e.cost, e.lower_bound, e.gap_percent, e.proven_optimal

inst.lower_bound()

inst.nearest_city(initial_city=None)        # a city number, or "all"
inst.cheapest_insertion(initial_city=None)
inst.regret_insertion(k=2, initial_city=None)
inst.greedy_edge_matching()
inst.swap(order, move="best")               # or "first"
inst.two_opt(order, move="best")
```

**Input**

- Anything NumPy can turn into an array of the right shape. Input is always copied and held as `f64`.
- `metric` is `"euclidean"`, `"rounded"` (to nearest, TSPLIB `EUC_2D`) or `"rounded_up"` (`CEIL_2D`).
- Cities are numbered 0 to n-1. The matrix diagonal is never read.
- **Endpoint modes:**

| Mode | Arguments |
|---|---|
| Round trip | none |
| Fixed start and end | `path=True, start=a, end=b` |
| Fixed start, free end | `path=True, start=a` |
| Both ends free | `path=True` |

- **Symmetry** is detected: two costs are equal within a relative 1e-12, and one of them is then used for both directions.

**Results**

- `order` is a NumPy array of city numbers, without the first city repeated at the end.
- Round trips begin at city 0. On symmetric instances they go to the lower-numbered neighbour of city 0 first, and paths with both ends free begin at the lower-numbered end.
- `cost` is recalculated from the final order and the original costs, never the search's running total (ticket 20).
- `gap_percent` is relative to the lower bound. If the bound is 0, the gap is 0 for a cost of 0 and infinite otherwise.
- The cost of a locked edge or dummy city never appears in cost, bound or gap (ticket 05).

**Time budget**

- In seconds, covering everything inside the call, but not creating the instance.
- Required in `solve`. If it is too short for the starting tour, `solve` finishes that tour, runs over and returns it.
- Optional in `solve_exact`. `lower_bound` and the named heuristics have none.

**Seed:** only in `solve`, without a promise of identical results, because the search cools down by the clock.

**Threads:** only in `solve`. The default is all physical cores. Section 6 says which instances use more than one.

**Ctrl-C:** the call runs on a worker thread with a stop flag. The calling thread waits with the GIL released and checks for signals. Every method then raises `KeyboardInterrupt`, and the incumbent is lost. This only works from Python's main thread.

**Errors:** only `ValueError` and `TypeError`, naming the exact problem, for example "cost from city 3 to city 7 is NaN". Rejected are:

- `NaN`, infinite or negative costs, and non-finite coordinates
- costs so large that a tour's total would overflow
- 0 cities
- `start` or `end` without `path=True`
- `end` without `start`. The message explains the workaround: pass the city as `start`, transpose an asymmetric matrix, reverse the result.
- `start == end` in a path with 2 or more cities
- an `initial_city` when the start is fixed (ticket 12)
- an `order` passed to `swap` or `two_opt` that does not fit the instance or its endpoint mode (ticket 12)

**Tiny instances:** 1 city gives `[0]` at cost 0. A round trip of 2 cities counts both costs.

## 4. Building blocks

**Costs** (ticket 05)

- `f64` everywhere. Coordinates are never turned into a matrix.
- The kind of instance is resolved at compile time: metric or matrix, symmetric or not, with or without locked edge and dummy city. So plain symmetric round trips never pay for the rest.
- A move counts only if it gains more than a tolerance: 1e-7 times the mean edge of the starting tour, and at least 1e-12 times the largest cost.

**Tour** (ticket 09)

- An array of cities plus their positions. The search uses only `next`, `prev`, positions, the city at a position, one call that applies a whole move, and undo. A different structure can replace the array later behind this interface.
- A move is written in whole stretches, not city by city, and everything except the longest stretch is rewritten.
- With coordinates, cities are first renumbered along a Hilbert curve. This gave 40 to 45% more kicks.

**k-d tree** (tickets 18, 21): finds the nearest cities, also per quadrant, and checks all pairs for the lower bound. When searching a quadrant, skip boxes that only touch the city's own x or y (`>=`, not `>`). Otherwise 50,000 cities on a line take 21.6 s to prepare instead of 1.5 s.

**City prices** (tickets 13, 18, 21): one routine serves `solve` and `lower_bound`. It builds spanning trees on a sparse graph and moves prices by the degrees.

- It must end when all cities are in one place (mean edge 0). The prototype once hung there.
- The value of a tree on the sparse graph is not a valid lower bound.

**Dynamic programming** (ticket 16): returns the best order, not only its cost, for up to 14 cities in all endpoint modes. The prototype returns only the cost for paths.

**Fixed-kicks mode** (tickets 10, 22): not public. It fixes everything that otherwise depends on the clock: the number of kicks, cooling, route kicks, price rounds, and the share of time for trying both asymmetric searches. Tests and the quick benchmark need it.

## 5. Default solve, symmetric

`solve` uses dynamic programming up to 14 cities and returns within about 10 ms, without claiming optimality. From 15 cities on it uses the whole time budget:

1. **Candidate set,** 8 per city.
   - Coordinates: the 5 with the smallest alpha, filled up with 2 per quadrant, then the nearest.
   - Matrix: a spread-out selection that needs no coordinates. Take the cheapest city, drop all cities that are closer to it than to the current city, and repeat. Fill up with the cheapest.
2. **City prices,** coordinates only: up to 100 rounds on a sparse graph with 3 neighbours per quadrant, at most 20% of the budget. Estimate the number of rounds from a later round, not the first: the prototype overran the 20% (ticket 21). Steps start at one mean edge and shrink to 1% of it. The search works on distances plus prices.
3. **Start:** greedy edge matching, always.
4. **Local search** until no city is left in the queue. It exchanges up to 4 edges in sequence, takes the first improvement, and tries 8, 8 and 3 candidates at successive levels. A move is fully evaluated before anything is written.
5. **Kicks** until the time is up. Change the tour, repair it with the local search, then keep or undo everything.
   - **Local kick:** a double bridge whose 4 cuts come from random walks of 10 steps on the candidate graph. With coordinates, half of the kicks start at the worst placed of 8 random cities.
   - **Route kick** (ticket 15), coordinates only: pick a long edge and 1 to 3 of the 8 long edges closest to it, and reconnect them in the cheapest of 4 random ways. An edge is long if it costs over 5 mean edges more than the cheapest candidate of either of its cities. Route kicks get at most 60% of the time, and a local kick always follows. Keep the list of long edges up to date instead of rescanning.
   - **Acceptance:** a result that is worse by w is kept with probability exp(-w / (T x mean edge)). T falls linearly to 0. It starts at 0.1 per millisecond of budget per city, kept between 0.1 and 1, and at 0.3 for matrices. For route kicks it starts at 4 per millisecond of budget per city, at most at 4 and never below that of the local kicks: long edges cost so much that otherwise only cheaper routes would be kept ([ticket 01](../closing-the-gaps/issues/01-coordinates-gate-misses.md)).

**Combining tours** ([ticket 06](../closing-the-gaps/issues/06-eax-as-an-option.md)): round trips and paths with enough budget replace step 5 by edge assembly crossover (EAX), on one core unless said otherwise below: at least 3 ms per city for up to 10,000 cities given as coordinates, 3 ms for up to 1,500 with a symmetric matrix, and 5 ms for up to 1,500 with an asymmetric one ([ticket 09](../closing-the-gaps/issues/09-bring-paths-and-asymmetric-on-par.md)). With coordinates and several threads, the limit is 31,623 cities, and from 10,000 cities on all threads combine tours together ([ticket 11](../closing-the-gaps/issues/11-eax-on-several-cores.md), [ticket 09](../closing-the-gaps/issues/09-bring-paths-and-asymmetric-on-par.md)). Up to 300 tours, the first from the greedy start and the others from random starts, made by step 4 in at most half of the time, get combined until they no longer get better. Then it starts again with the best tour and new ones, until the time is up.

The numbers are the prototype's settings and the starting point. They may be tuned, on generated instances only, never on the benchmark instances.

**Paths** (ticket 17)

| Mode | How it becomes a round trip |
|---|---|
| Fixed start and end | a locked edge between the two |
| Fixed start, free end | a dummy city, locked to the start |
| Both ends free | a dummy city |

- Every city gets the dummy city as a candidate in place of its dearest one. The dummy city's own row holds the 8 cities with the smallest alpha. Without prices, it holds those whose second cheapest edge is dearest.
- In the price rounds, the dummy city starts at the longest edge of the tree over the real cities, and its rise per round is capped. A locked edge goes into the tree first.
- Greedy edge matching stops at one path. Then the dummy city closes it.
- The random walks of the kicks never pass through the dummy city.

## 6. Several cores

(ticket 19, extended by the user on 2026-12-24)

**Which instances:** coordinates with at least 10,000 cities, as round trips and as paths, unless `solve` combines tours (section 5). Everything else uses one core, whatever `threads` says, and the docs state this.

**How it works**

1. Candidate set, prices, start and first local search run on one core.
2. The rest of the time is split into 5 rounds. In each round, the tour is cut into one piece per thread, at new places every time.
3. For the first three quarters of a round, each thread searches its piece as a path with fixed ends. So the pieces always join back into one tour.
4. For the last quarter, one thread searches the whole tour. Without it, clustered instances end worse than on one core.

All pieces share one cooling schedule. Each piece has its own random seed.

**Paths were never built in parallel.** Suggested: cut only the real path and leave the dummy city or locked edge out of all pieces. The ends of the whole path then change only in the last quarter of each round. Section 11 has the check that paths really gain.

## 7. Default solve, asymmetric

(tickets 14, 17, 20, 25, 26; version-one ticket 27 for steps 3 and 4)

Always a matrix, always one core, worked on without conversion. There are two searches. Both share the array, the kick-and-undo loop and the time budget with the symmetric search.

- **Without reversals:** exchanges 3 or 5 edges, trying 5, 5, 3 and 3 candidates. Kicks swap two neighbouring stretches, together at most 50 cities. Starting temperature 0.1, in units of how much dearer the fifth candidate is than the first, leaving out the largest tenth. If that is more than 30 mean edges of the 1-tree, it comes from missing connections, and the mean edge is the unit.
- **With reversals:** the symmetric matrix search from section 5 on the average of both directions. Where each city has a large cost of its own, such as a service time, prices are added to every arc first: without them, such costs hide the distances. That is where the cheapest way into or out of each city, in the given matrix, spreads (standard deviation) more than 10 units of the temperature above, and wherever the unit is the mean edge because most cities have few connections. Elsewhere the prices made the tours a little worse on the stilt crane instance (version-one ticket 20), so none are added. The mean edge that the temperature goes by is the one of the matrix searched. The exact cost of a reversal comes from running sums, kept in blocks of 128.

**Which one runs**

1. If one price per city makes the matrix symmetric, only the search with reversals runs, with the prices of the assignment problem. For round trips that is then the plain symmetric search.
2. Otherwise calculate prices: first the assignment problem, then up to 300 rounds with 1-trees (at most 20% of the budget), with separate prices for leaving and entering a city.
3. Take how far the assignment bound is below the 1-tree value, per city, in the unit of the temperature above. If that is at most 0.05, only the search without reversals runs. A service time per city raises both bounds alike, so it does not change this.
4. If it is more, or if the unit is the mean edge because most cities have few connections, both run for a tenth of the remaining time each, with the prices from step 2. The better one continues from its tour.

**Details that matter**

- Candidates for the search without reversals are the 8 cheapest arcs out of and into each city, by cost plus prices. Break ties at random.
- Prices count only if the tree is still better after adding the arcs that became cheap. Centre the prices for leaving and entering, so that they cannot drift apart.
- Assignment: build a full matching first and add its arcs, run Jonker and Volgenant's row reduction, and skip most of the matrix in the scans. Never cut it short.
- Keep one matrix and rewrite it in place between the two searches. Reserve the space for two dummy cities beforehand. 10,000 cities then need about 0.8 GB, besides the copy of the matrix that the `Instance` keeps. From Python, that is 1.6 GB besides the NumPy array, which the user may delete.
- Setup takes 2 to 8 s at 10,000 cities. A shorter budget is overrun.

**Paths**

- With reversals: locked edge and dummy city as in section 5. The lock has a direction: end to start, or dummy city to start. Keep the per-city share of the direction differences, because it does not cancel out at the ends of a path.
- Arcs that no path can use (into the start, out of the end) get the cost of their way back there, so that they do not distort the average.
- If one price per city makes the matrix symmetric, the edges of the dummy city hold what each city adds at the ends of the path. With both ends free there are then two dummy cities with a locked edge between them, because beginning and ending in a city cost different amounts.
- Without reversals: a changed matrix and no locks.

| Mode | Changed matrix |
|---|---|
| Fixed start and end | the two merge into one city, left like the start and entered like the end |
| Fixed start, free end | the way back into the start costs nothing |
| Both ends free | a dummy city with a row and a column of zeros |

- The bounds for steps 2 to 4 are calculated on the changed matrix.

## 8. Exact solve

(tickets 08, 16, 20)

One branch and bound for symmetric and asymmetric instances, on the original costs, with 1-trees as the lower bound.

1. **Start:** the incumbent comes from the heuristic solve, about n/500 s, counted in the budget. Small instances get less: below about 100 cities a quarter of 0.1 s proved as many.
2. **Root:** the 100 rounds from section 9, then a check of all pairs that keeps only the edges a better tour could use. Then a patient ascent on that short list: halve the step after 100 rounds without progress, and stop at a thousandth of it. Asymmetric instances start from the assignment's prices.
3. **Exclude and require edges** against the incumbent, in every part of the search. This is by far the most important extra.
4. **Branch** by trial: take the 5 edges Shutler's rule likes best, try both sides of each with 10 rounds, and choose the largest product of the two increases. Work depth first, the side with the edge required first.
5. **Prices** carry over from the last part handled, not from the parent.
6. **Restart** from the root when a better tour halves the gap.

Edges are marked as free, required or excluded. Costs never change.

**Proven optimal** (ticket 05)

- Whole-number costs and tour totals below 2^53: no cheaper tour exists.
- Fractional costs: no tour is cheaper by more than one billionth of the incumbent's cost, not counting a locked edge.
- The solver detects which case applies.

**Rounding margin:** subtract 16 (n + 1) x machine epsilon x (cost of the chosen edges + sum over cities of |price| x (edges at the city + 2)) from every bound. This holds only if the tree is the cheapest under exactly the computed keys. An edge's key must be the same from both ends, so add the two prices first.

**Endpoint modes:** a locked edge that is required from the start at cost 0, and a dummy city with cost 0 to all others.

**When it stops**

- When the budget runs out, it returns the incumbent, the lower bound and `proven_optimal=False`.
- If too many edges remain after the root, it does the same, even without a budget. The limit must cover edges times search depth and keep memory below 1.5 GB. One open part takes about 3.3 MB at 1,000 cities.
- The root reserves time for one check of all pairs. Without it, the only valid lower bound is 0, or the assignment bound.

## 9. Lower bound

(ticket 18)

`lower_bound()` needs no tour and gives the same result on every run.

1. Sparse graph: the 8 nearest cities plus 2 per quadrant. For matrices: the 8 cheapest per row (asymmetric: 8 out and 8 in), plus each city's 5 most promising edges to the groups that Kruskal joined later.
2. 100 rounds, or 1,000 for asymmetric instances. Steps start at the mean edge and shrink to 0.3% of it. For symmetric matrices, from the second round on, a city counts with at most 8 edges or twice as many as it counted with in the tree before, whichever is more. Otherwise a price can jump too high to come back.
3. Extra steps for whole clusters: each part Kruskal joins on the way to the first tree is priced like one big city, with weight 0.2 and its degree limited to -1 to 1. `solve` does not use these (ticket 21).
4. Check all pairs, once halfway and at the end, and repeat until no pair is missing. Use the k-d tree for coordinates, and go row by row for matrices.
5. Subtract the margin from section 8. Round up for whole-number costs.
6. For coordinates: if the last check took away more than 0.1%, run the rounds once more from prices of 0, on the graph with the added edges and with a check every 10 rounds. Return the higher bound. None of the gate's instances needs this.

- **Asymmetric:** start from the assignment's prices, or from the equalising prices if one price per city makes the matrix symmetric. If the assignment's own value is higher, return that.
- **Fallback:** also calculate the tree without prices after a full check, and return the higher value.
- **Endpoint modes:** leave the invented city between end and start out of the tree. The bound is the spanning tree of the real cities plus the prices of the two ends. No locked edge and no dummy city is needed.

## 10. Named heuristics

(ticket 12)

They run on their own, for teaching and comparing. All work on symmetric and asymmetric instances and in all endpoint modes. Each follows its exact rule at every size, without a size limit.

| Method | Rule |
|---|---|
| `nearest_city` | go to the nearest unvisited city; a fixed end comes last |
| `cheapest_insertion` | insert the city that costs least, at its best position. Cache the cheapest outside city per tour edge. |
| `regret_insertion` | insert the city with the largest regret for `k` (2 or more). Ties go to the cheapest insertion, then the lowest number. With fewer than `k` positions, take the cheapest insertion. |
| `greedy_edge_matching` | take the cheapest edge that still fits, until one tour or path is left |
| `swap` | exchange two cities until no exchange helps |
| `two_opt` | reverse a stretch until no reversal helps |

- `initial_city=None` means city 0, or the fixed start. `"all"` tries every city and keeps the best.
- `move="best"` takes the best move per step, `"first"` the first improving one. Every possible move is checked, and there is no step limit.
- **Paths:** insertion never goes before a fixed start or after a fixed end. At a free end, a city can be added outside for the cost of one edge. Greedy edge matching gives a fixed end only one edge, never joins the two fixed ends too early, and never uses a dummy city. `swap` and `two_opt` never move a fixed city, and `two_opt` can also reverse everything up to a free end.
- **Asymmetric:** greedy edge matching gives each city at most one edge in and one out. On round trips, `two_opt` checks reversing a stretch and reversing the rest, because the results differ.

## 11. Tests and release checks

### Tests on every push

(ticket 22)

On GitHub, Linux x86-64, fixed seeds, at most 5 minutes. A version with many more instances runs by hand before a release.

- **Every move and undo** of the search is checked against a full recalculation, for all kinds of instance and endpoint modes.
- **Small instances against dynamic programming:** `solve`'s search (called directly, since `solve` itself would use dynamic programming) and `solve_exact`. The exact solve starts from a deliberately bad tour in half of the cases, because an optimal start would hide a wrong bound.
- **Lower bounds** never exceed the optimum, in any endpoint mode.
- **Search quality on small instances:** a test fails if the optimum is missed more than twice as often as when the test was written, or if a tour is more than 5% too long. At least 1 miss in 100 is always allowed.
- **Named heuristics:** symmetric round trips with whole-number costs against corrected copies of the user's notebook functions, everything else against brute force on tiny instances.
- **Several threads:** the result is a valid tour or path with the right ends and cost, and a fixed number of kicks and threads gives the same result twice. Matrices and instances below 10,000 cities accept `threads` and use one core.
- **Special cases:** all cities in one place, duplicates, cities on a line, many ties, missing connections at 1e9, all three metrics in every method, 1 to 4 cities in every method and mode.
- **Python:** input checks, error messages, Ctrl-C, results in the promised order.

Before a release, the Python tests run against the finished wheels on all four platforms, with both wheels each.

### Release gate

Run by hand on one machine, on demand. Comparisons use `threads=1`. Excess is the median over five seeds, except where the average over 12 instances counts: there it is one seed on each, and after a miss ten new ones on each.

**Heuristic solve, coordinates** (ticket 11): 1, 10 and 60 s on pcb3038, fnl4461, xmc10150, E10k.0, C10k.0 and d18512; 10 and 60 s on E31k.0, C31k.0, pla85900, E100k.0 and C100k.0. Clustered instances and circuits also as groups of 12, where the average counts (changed by the user on 2026-12-27, [ticket 01](../closing-the-gaps/issues/01-coordinates-gate-misses.md)): C10k, C31k and C100k are the instance ending in .0 and seeds 601 to 611, G3k and G10k are circuits on a grid with 3,000 and 10,000 cities (`circuit.py N SEED grid`), seeds 601 to 612.

1. No worse than the prototype: at most 0.10 points or 25% above its excess, whichever is larger. C10k, G3k and G10k (1, 10 and 60 s) and C31k and C100k (10 and 60 s) count as groups. pcb3038 and xmc10150 are only reported. Without a known best tour, as for all new instances of the groups, excess is measured against the best tour of all runs. It is then smaller, so mostly the 0.10 points apply.
2. Level with linkern, and with fast-tsp where it runs: at most 0.10 points above. Exempt are pla85900, and xmc10150 against fast-tsp.
3. Path modes: rule 1 for all three on E10k.0 and the group C10k at 1 and 10 s. The ends are the first and last city of the file. Excess is measured against the best path of all runs.
4. A miss is repeated once with ten new seeds for both sides. Only a second miss counts.

**Heuristic solve, asymmetric** (tickets 14, 27), 1 and 10 s:

1. ftv170, rbg443, rtilt1000.20, disk1000.20, shop1000.20 and super1000.20: at most 0.35% at 1 s and 0.10% at 10 s, and no worse than the prototype.
2. code253 and the stilt instances, as round trips and in the three path modes: no worse than the prototype. For stilt, the average over 12 instances counts, stilt1000.20 and stilt1000.23 to stilt1000.33 (changed by the user on 2026-12-26, [ticket 07](../closing-the-gaps/issues/07-stilt-fixed-ends.md)).

**Several cores** (ticket 22, paths added by the user): E100k.0 and pla85900, 10 s, three seeds. The median cost with 4 threads must be lower than with 1, for round trips and for each path mode.

**Exact solve** (tickets 16, 20), 10 s including the start, on ticket 16's 143 instances: no wrong proof, no bound above a known optimum, and at least this many proven:

| | Cities | Proven, at least | Now |
|---|---|---|---|
| Symmetric | up to 107 | 51 of 55 | 54 |
| | 108 to 160 | 14 of 19 | 16 |
| Asymmetric | up to 60 | 10 of 13 | 11 |
| | 61 to 107 | 20 of 26 | 22 |
| | 253 to 443 | 4 of 6 | 5 |

**Lower bound** (ticket 18): never above a known optimum. At most 1 s at 10,000 cities and 10 s at 100,000, given as coordinates. Gap at most 1% on the instances in ticket 18's table "Time and gap for coordinates", and 2% on xmc10150.

**Which prototype the gate compares with.** It must stay buildable until version one passes:

| Check | Commit | Solver |
|---|---|---|
| Coordinates, round trips | `d1d3fbe` | `proto-array` in `bench/bench.py` |
| Coordinates, path modes | `9486fc7` | `proto-array` settings with `--path` |
| Asymmetric | `dc9f9aa` | `--mode mix` |

### Goals

They do not block a release.

- **Heuristic solve, coordinates:** a median no higher than LKH's at 10 and 60 s everywhere, and no higher than the best rival's on pla85900 and xmc10150 at every budget.
- **Heuristic solve, asymmetric:** 0.00% at 10 s on the six instances with a known optimum.
- **Exact solve:** pr76, kroB150 and kroA200 within 60 s, and asymmetric instances of 100 to 200 cities.
- **Lower bound:** within 0.05% of the published Held-Karp values.

### Quick benchmark

(ticket 22)

By hand, about 5 minutes: the new version against the last release, side by side, one core, fixed kicks, fastest of three runs. It warns from 10% slower per kick and never blocks a release. It also records peak memory.

Cases: uniform and clustered cities, a symmetric matrix, an asymmetric matrix that tries both searches, `lower_bound` at 100,000 cities, and one exact solve that finishes.

### Work on the benchmark scripts

`bench/bench.py` cannot run the gate yet. It needs:

- fresh runs instead of skipping those in `results.jsonl`, five seeds, the repeat with ten new seeds, and the comparison itself
- paths, `--mode mix`, code253 and stilt1000 (`stiltgen 1000 SEED 2 1 4 1000000`, seeds 20 and 23 to 33), several threads, and the gates for exact solve and lower bound
- the released wheel, installed in a clean environment, as the version under test

**Move out of the Git-ignored `bench/work/` before it is lost:** the list and generator commands of the exact gate's 143 instances (`t16/final`, `t16/gen.sh`), and the reference costs of the 45 generated symmetric ones (`t16/refs.json`). For the others, use the published optima, or the proven costs in `t16/final.jsonl` and ticket 20's runs. The clustered ones come from the DIMACS generator `portcgen` with `CLUSTERFACTOR` set to 10. Patch it in `setup.sh` and don't commit its source. Instances and rivals are downloaded, never committed.

## 12. What the docs must say

- **Quick start,** and when to use coordinates or a matrix. Latitude and longitude must be projected first, or passed as a matrix.
- **Matrices:** memory by size, and up to about 10 s of setup at 10,000 cities. For a missing connection, enter a large finite cost. For noisy, nearly symmetric matrices, average the matrix with its transpose.
- **Cores:** `solve` uses all physical cores by default, but only for coordinates with at least 10,000 cities. Everything else uses one core, and so do instances where it combines tours, except from 10,000 to 31,623 cities.
- **Exact solve:** "usually proven within 10 s: symmetric up to about 150 cities, asymmetric up to about 80, often up to 100. No promise." Name pr76 and p43 as exceptions. Explain both meanings of proven optimal, and that very large instances stop after the root even without a time budget.
- **Lower bound:** "about 6 seconds per 100,000 cities given as coordinates. Even an optimal tour typically shows a gap of 0.5 to 0.9%, on some instances more. If the cities lie along a line or in a long, narrow strip, the bound can be as low as half the optimum, a gap of 100%." Also time and memory at 1 million cities (76 to 93 s, 0.45 GB, measured in ticket 15 of version one).
- **Named heuristics:** rough times by size, a pointer to `solve` for good tours, and that cheapest insertion is what the user's articles call greedy insertion.
- **Ctrl-C** only works from Python's main thread. `seed` does not promise identical results.
- **Published benchmarks** state where we trail: pla85900 against linkern (0.54 points at 10 s, 0.27 at 60 s) and xmc10150 against fast-tsp (0.09 at 1 and 10 s, 0.01 at 60 s). Replace these prototype numbers with the release's own.

## 13. Filled in while writing this spec

No ticket decides these points. Each is the simplest choice that fits the rest, and easy to change:

- **Rust API:** the same `Instance` and methods as in Python, with errors as `Result`.
- **Threads in use:** at most one per 1,000 cities, the prototype's own limit. It only matters with more than 10 cores.
- **Counting physical cores:** the `num_cpus` crate. Rust's standard library only counts logical ones.
- **If paths fail the check for several cores,** they use one core in version one.
- **The stilt instances** in the asymmetric gate are stilt1000.20, the same seed as the other generated ones, and eleven seeds that were never used before, 23 to 33. One alone can be 0.5% off either way, whatever the solver's seed.
- **Route kicks and aimed local kicks** run only for coordinates, as in the prototype settings behind the gate. Their effect on matrices was not measured.

## 14. Build order

Each step ends with its tests from section 11 passing.

1. **Packaging trial:** both crates with one dummy method, wheels on all four platforms, Ctrl-C.
2. **Instance:** input checks, metrics, symmetry, endpoint modes, result order. Dynamic programming up to 14 cities.
3. **Named heuristics.** Greedy edge matching is also the start of `solve`.
4. **Symmetric solve:** array, local search, both kicks, prices, paths. Then the gate for coordinates.
5. **Several cores** for coordinates, round trips first, then paths.
6. **Lower bound,** which shares the k-d tree and the prices.
7. **Asymmetric solve,** then its gate.
8. **Exact solve,** then its gate.
9. **Docs, quick benchmark, full gate, release.**

## 15. Known limits and unmeasured points

- **pla85900** stays behind linkern. The cause is unknown.
- **Clustered instances** can trap the search in a wrong route between clusters, most of all with a fixed start: up to 1.5% off for nearly every seed on one instance.
- **1 million cities:** the prototype's price step needs more than 1.5 GB, while the whole lower bound takes 0.8 to 0.9 GB. Using one routine for both should fix this. On clustered cities, route kicks spend most of their time looking through all long edges.
- **`amat` matrices** (random costs) of 10,000 cities stay far off: 10% above the lower bound after 60 s.
- **No real road matrix** was measured. It needs a download, and so the user's permission.
- **Never tried together:** the exact solve's root with the k-d tree check.

## 16. After version one

- [ ] **Reminder from the user: try more cores everywhere.** That means matrices, asymmetric instances, fewer than 10,000 cities, and also `solve_exact`, `lower_bound` and the setup of `solve`. The API stays the same for `solve`, because `threads` already exists.
  - First idea for small instances and matrices: one independent search per thread with its own seed, and the best tour wins. It could rescue runs that get stuck: 6 of 48 did with fixed ends on clustered cities.
  - For asymmetric instances: run both searches at the same time instead of one after the other. This needs a second copy of the matrix.
  - Measure first whether it is worth keeping all cores busy: on the asymmetric gate instances, three runs of 10 s differed by at most 0.02 points.
- [ ] Manhattan and maximum metric for coordinates. The user postponed the decision.
- [ ] Improving a tour the user passes to `solve`.
- [ ] A two-level list for around 1 million cities. It was about twice as fast there on uniform cities.
