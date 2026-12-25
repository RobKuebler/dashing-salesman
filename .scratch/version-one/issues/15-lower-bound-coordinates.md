# 15: Lower bound for coordinates

**Spec:** [section 9](../../tsp-solver/spec.md), [section 8](../../tsp-solver/spec.md) (rounding margin) and [section 11](../../tsp-solver/spec.md) (gate). Reasons: design ticket [18](../../tsp-solver/issues/18-large-lower-bound.md).

**What to build:** `lower_bound()` returns a cost that no tour or path of the instance can beat, for coordinates in every endpoint mode, within seconds at 100,000 cities.

**Blocked by:** 08, 11

**Status:** resolved

- [x] The bound is calculated as in section 9: sparse graph, 100 rounds with the price routine from ticket 08, extra steps for whole clusters, and the check of all pairs with the k-d tree.
- [x] The extra steps for clusters are not used by `solve`.
- [x] The rounding margin is subtracted, and the result is rounded up for whole-number costs. An edge's key is the same from both ends.
- [x] The fallback works: the tree without prices is also calculated after a full check, and the higher value is returned.
- [x] Paths leave the invented city out of the tree, as described in section 9.
- [x] The result is the same on every run. 1 city and all cities in one place work, and Ctrl-C works.
- [x] Tests on small instances show no bound above the optimum from dynamic programming, in any endpoint mode and with all three metrics. The k-d tree check is tested against checking every pair directly.
- [x] The gate runner has the lower bound gate from section 11, and it passes.
- [x] Time and memory at 1 million cities are measured and noted under `## Comments`.

## Comments

**2026-12-24, built.** The gate and the time at 1 million cities were measured afterwards, see the end.

**Why no pair is missed and no bound is too high.** The full arguments stand in the code, at `Check::missing`, `Check::bound_from` (`lower_bound.rs`) and `PricedSearch::cost` (`kd_tree.rs`). In short:

- The check looks at every pair of cities once, at the edge that joined their parts of the tree. If no pair is cheaper than that edge, the tree is the cheapest one.
- Trees, check and closing edge all compare the same rounded number, cost + (price a + price b). It is the same from both ends, because the two prices are added first and coordinates are only used through squared differences.
- A box is skipped by a number that goes through exactly the same steps, with the distance to the box instead of to the city, and the lowest price in the box instead of the city's. Subtracting, squaring, adding, the root, rounding and rounding up never turn a smaller input into a larger result, not even when the computer rounds. So the number for the box is never above that of a city in it.
- What rounding can still add to the bound is less than the margin from section 8, for any prices. Rounding errors in the reported cost of a tour are included.

**Decided while building:**

- **What closes a round trip.** The prototype leaves out the leaf of the tree whose second cheapest edge costs most. Here it is any city, because the dearer of a tour's two edges at a city always costs at least as much as the second cheapest edge there. That is simpler, and the bound is never smaller.
- **The tree without prices is checked first,** not last. This also joins the sparse graph if it falls into parts, so the price rounds start from the true cheapest tree.
- **The factor from step to step is a constant,** because calculating it could differ in the last digit from machine to machine.
- **Tests start with a graph that lacks nearly all edges,** besides the normal way. With few cities, the normal graph has almost all of them, and a missing check would go unnoticed.

**Against the prototype** on six generated instances with 3,000 to 30,000 cities, uniform, clustered and circuit-like: the bounds are within 0.005%.

**Long runs,** release build: with `DASHING_SALESMAN_TEST_REPEATS=1000`, no bound was above the optimum on 660,000 instances with 1 to 11 cities, in all metrics and endpoint modes. The same holds for 324,000 instances with very large, very small and very distant coordinates (one-off run with 600 seeds instead of 1).

**Memory at 1 million cities:** the whole Python process peaks at 0.44 GB for E1000000.11 and 0.45 GB for C1000000.11, of which loading the file already takes 0.28 GB. The bounds are 708.55 and 328.86 million, as in design ticket 18.

**Weak spot besides lines:** many cities that share very few places. With 100 cities at each corner of a rectangle, the bound is 100 and the best tour costs 140. The prototype has the same weakness (103). The bound is valid, and with the 900 places of design ticket 18 the gap is 0.1%.

**`solve` is unchanged:** with fixed kicks it returns the same orders and costs as 2e4a620 on 5,760 small instances and in 24 runs on 3,000 to 10,000 cities, in all endpoint modes. Its price rounds only check once per tree that nothing has to be closed.

**The gate:** `gate.py --part lower-bound` runs it alone, `--part coordinates` runs what there was before, and without `--part` both run. It covers the 12 instances of design ticket 18, and the three path modes on E10k.0 and C10k.0. No optimal paths are known for these, so a path bound must not be above a path that the solver finds in 1 s. The time limit is 1 s up to 10,150 cities and 10 s above that. pla33810 was missing in `setup.sh` and `INSTANCES.sha256` and is there now. It comes out of the same download as the others.

**To measure on an idle machine:**

The wheel first (about a minute):

```bash
uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

The gate for the lower bound, about 1 minute:

```bash
uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl --part lower-bound --data /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work
```

Time and memory at 1 million cities, 2 to 3 minutes for both files. The script is in the notes folder of this group of sessions:

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python /home/robert/.config/Claude/side-session-notes/local_e415d37f-147d-4e0e-a73a-764c62860937/15-checks/time-and-memory.py /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/tune/{E1000000,C1000000}.11.tsp
```

**2026-12-24, the gate passes.** `fdd54e6`, i5-10300H, one core, nothing else building or measuring. A browser used up to 60% of another core at the start. The gap is to the optimal or best known tour. In path modes it is to a path found in 1 s, and not judged.

| Instance | Mode | Time | At most | Bound | Tour or path | Gap | Result |
|---|---|---|---|---|---|---|---|
| pcb3038 | tour | 0.11 s | 1 s | 136552 | 137694 | 0.84% | passed |
| fnl4461 | tour | 0.16 s | 1 s | 181521 | 182566 | 0.58% | passed |
| xmc10150 | tour | 0.49 s | 1 s | 27948 | 28387 | 1.57% | passed |
| E10k.0 | tour | 0.43 s | 1 s | 71342025 | 71865826 | 0.73% | passed |
| C10k.0 | tour | 0.57 s | 1 s | 32757451 | 33001034 | 0.74% | passed |
| d18512 | tour | 0.82 s | 10 s | 641944 | 645238 | 0.51% | passed |
| E31k.0 | tour | 1.64 s | 10 s | 126437853 | 127282138 | 0.67% | passed |
| C31k.0 | tour | 1.75 s | 10 s | 59131610 | 59545390 | 0.70% | passed |
| pla85900 | tour | 4.74 s | 10 s | 141661081 | 142382641 | 0.51% | passed |
| E100k.0 | tour | 5.39 s | 10 s | 224274371 | 225784127 | 0.67% | passed |
| C100k.0 | tour | 5.84 s | 10 s | 103861875 | 104617752 | 0.73% | passed |
| pla33810 | tour | 1.72 s | 10 s | 65633155 | 66048945 | 0.63% | passed |
| E10k.0 | fixed | 0.38 s | 1 s | 71337712 | 72147889 | 1.14% | passed |
| E10k.0 | start | 0.39 s | 1 s | 71323224 | 72103374 | 1.09% | passed |
| E10k.0 | free | 0.40 s | 1 s | 71308558 | 72121825 | 1.14% | passed |
| C10k.0 | fixed | 0.46 s | 1 s | 32721396 | 33423582 | 2.15% | passed |
| C10k.0 | start | 0.45 s | 1 s | 32589080 | 33114867 | 1.61% | passed |
| C10k.0 | free | 0.45 s | 1 s | 32483006 | 32890476 | 1.25% | passed |

**Time and memory at 1 million cities,** one core. Memory is the peak of the whole Python process:

| Instance | Cities | Time | Memory |
|---|---|---|---|
| E100000.11 | 100,000 | 5.5 s | 74 MB |
| C100000.11 | 100,000 | 6.1 s | 77 MB |
| E1000000.11 | 1,000,000 | 92.5 s | 434 MB |
| C1000000.11 | 1,000,000 | 76.2 s | 447 MB |

That is slower than the 70 s in the design, but with half the memory. The docs now give these numbers.

**2026-12-24, weak for clusters far apart.** For round trips through few clusters, the bound can be far too low, although it stays valid: 400 cities in 10 clusters have a gap of 27%, 401 in 5 clusters 56%, 3,000 in 20 clusters 24%. Paths are hardly affected.

- **Cause:** the sparse graph has few edges between clusters, and the price rounds push prices up against the pairs it lacks. With 400 cities in 10 clusters, the value on the graph is 3.447 million after the last round (good tour: 3.454 million). Then the last check finds 82 missing pairs, and 2.338 million are left. The tree without prices gives more, so its 2.727 million are returned. This is what design ticket 18 describes in "When the last check takes the bound away".
- **What does not help:** repeating the check halfway until no pair is missing, and more edges between clusters from the start, as for matrices. The second makes coordinates worse.
- **What helps:** if the last check takes away more than 0.1%, run the 100 rounds once more on the graph with the added edges, with a check every 10 rounds, and return the higher bound. The mean gap over 13 sizes from 150 to 3,000 cities falls from 11.0 to 1.0% with 5 clusters, and from 9.5 to 1.1% with 3. No bound gets lower. On the gate's 12 instances, the bounds are the same to the last digit, because the last check takes away at most 0.028% there.
- **Decided with the user on 2026-12-24:** this is built in, as step 6 in section 9 of the spec. All numbers are in `/home/robert/.config/Claude/side-session-notes/local_1690ef88-f535-4af9-a682-aa928e49bad3/lower-bound-clusters.md`. They come from an experimental version that does the same steps.

- **Open: the time,** which roughly doubles where the second pass runs. To measure on an idle machine, build the wheel once with and once without this change, and after each build run (the script has not been run yet):

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python /home/robert/.config/Claude/side-session-notes/local_1690ef88-f535-4af9-a682-aa928e49bad3/clustered-time.py
```

- **Matrices** with 2 to 5 clusters had bounds up to 25% too low for another reason, see ticket [16](16-lower-bound-matrices.md).

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `bound-of-clusters`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet. It compares `6249d8f`, the commit before the second pass, with the version under test.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). The second pass more than doubles the time where it runs: at 3,000 cities 0.13 → 0.30 s, at 10,000 cities 0.48 → 1.11 s, at 100,000 cities about 6 → 14 s (compared with `6249d8f`). It raises the bound there, by up to 50%. Where it does not run, time and bound are unchanged. The README says up to 14 s. The lower bound gate passes ([report](../results/2026-12-25-gate-lower-bound.md)).
