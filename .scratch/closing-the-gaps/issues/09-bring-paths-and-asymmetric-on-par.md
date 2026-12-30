# 09: Paths and asymmetric instances on par with symmetric round trips

**What to build:** Every trick that helps symmetric round trips is checked for paths and asymmetric instances, and adopted where it gains something.

**Blocked by:** 06 (decides what EAX looks like in `solve`)

**Status:** resolved

- [x] Every trick has a verdict for paths and for asymmetric instances: already used, adopted, or not possible or not worth it, with the reason.
- [x] A prototype and a measurement before anything goes into the library, on generated instances. The user decides what is adopted.

## Where to start

From reading the spec and code on 2026-12-28, nothing measured. "?" is not checked.

| Trick | Paths | Asymmetric |
|---|---|---|
| Candidate set, city prices, greedy start, local search, local kicks | used | used in their own form |
| Route kicks | with coordinates | missing |
| Kicks at the worst placed cities | with coordinates | ? |
| Renumbering along a Hilbert curve | with coordinates | needs coordinates |
| Several cores | with coordinates, from 10,000 cities | missing |
| EAX (ticket 06, branch `eax-in-solve`) | missing | missing |

- **Symmetric matrices** are behind too: no route kicks and no EAX. Neither needs coordinates, only costs.
- **EAX for paths:** run it on the round trip with the dummy city or locked edge. Merging subtours must never cut the locked edge.
- **Asymmetric:** reconnecting and merging must not reverse a stretch. See first how much there is to gain: the gate is already at 0 to 0.03% excess at 10 s. `stilt1000` is further off.
- **Paths:** the clustered miss of the gate is ticket 01, not this one.

## Comments

**2026-12-29, prototype built and measured, and the user agreed to the suggestions below.** Numbers: [results](../results/2026-12-29-paths-and-matrices.md).

- [x] **1, paths with coordinates:** in the library, with the limits of round trips.
- [x] **2 and 3, matrices:** in the library, with the limits in the last comment.
- [x] **4, dropped:** the code only remains on `gaps-t09-paths-asymmetric`.

### Suggestions

1. **Adopt EAX for paths with coordinates,** with the limits of round trips: from 3 ms per city, up to 10,000 cities.
2. **Adopt EAX for symmetric matrices,** same start, but only up to 1,000 cities for now. With random costs and 3,000 cities it was 8 to 12% longer, because the time ran out in the first stage. Matrices with uniform or clustered cities gained at 3,000 too, so finding the reason is worth it.
3. **Adopt EAX for asymmetric instances** from 10 ms per city, up to 1,000 cities.
4. **Drop** route kicks, aimed kicks and new numbers for matrices, and twice as many tours.

Nothing was measured between 1,000 and 3,000 cities, nor below 1,000. Before 2 and 3 go into the library, they need more instances there.

### Verdicts

| Trick | Paths with coordinates | Symmetric matrices | Asymmetric |
|---|---|---|---|
| Candidate set, greedy start, local search, local kicks | used | used | used in their own form |
| City prices | used | not worth it: no gain, and C3000.11 got far worse ([design ticket 14](../../tsp-solver/issues/14-asymmetric-search.md)) | used without reversals. With them only where cities have large costs of their own, for the same reason |
| Route kicks | used | not worth it, no steady gain | not worth it, no steady gain, also without reversals |
| Kicks at the worst placed cities | used | not worth it: only random costs gained, and EAX gains far more there | not worth it, no steady gain |
| New city numbers | used (Hilbert curve) | not worth it along a greedy tour: no gain, and half as much memory again | not worth it: no gain, and up to a third more memory |
| Several cores | used from 10,000 cities on, but no gain there either. EAX on one core is better. Below that too little gain (ticket 10) | not worth it, see below | not worth it, see below |
| EAX | **worth it**, from 1 ms per city | **worth it** up to 1,000 cities, above that not with random costs | **worth it** up to 1,000 cities from 10 ms per city |

**Several cores for matrices:** `solve` uses them only from 10,000 cities on, because below that they gained at most 0.12% (ticket 10, for coordinates). A matrix of that size needs 800 MB, twice that for asymmetric instances. This is a judgement from those numbers, not a measurement.

### What is built

On the branch `gaps-t09-paths-asymmetric`, because the changes sit in the middle of the library's search. With all switches off, it searches exactly like `main`: the trips of 504 random instances of every kind and endpoint mode are the same with a fixed number of kicks. The switches are environment variables and have to go before a merge. `prototype-paths/` on the branch runs it on a file, and lists them.

- **EAX for paths and symmetric matrices** needed little: a random start has to contain the locked edge, and merging subtours must not cut it. Everything else only touches edges that the parents do not share.
- **EAX for asymmetric instances:** the crossover sees every city as two halves, one to enter and one to leave, with a locked edge between them. That is a symmetric instance, and any exchange that keeps the locked edges keeps the direction of every arc. So nothing gets reversed, and the crossover stayed as it is. The first tours come from the asymmetric search that the library picks for the matrix.
- **Route kicks without reversals** need at least three long arcs, because two can only be joined as they were.
- **Not included:** cutting a matrix into pieces, and EAX on several cores (ticket 11).

**First impression, before the measurement:** one run of 4 s each with 1,000 cities: EAX was shorter for a clustered path, a clustered symmetric matrix, streets and stilt cranes, and level on `shop`. On random asymmetric costs (`amat`) it was 0.7% longer.

### Second night run

About 5 hours (2,508 runs), when the user says so. It uses the same program as the first one:

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/paths-night.sh sizes`

- **Question:** from and up to how many cities does EAX pay off for matrices, also with random costs?
- **Instances:** new ones, six per kind and size (seeds 851 to 856), with 200, 500, 1,000, 1,500 and 2,000 cities. Paths over matrices with 200, 1,000 and 2,000.
- **Budgets:** 3 and 10 ms per city for symmetric matrices, 5 and 10 for asymmetric ones. For paths over matrices only 3 (symmetric) and 10 (asymmetric).
- **Paths with coordinates and 50 to 500 cities** at 3 ms per city are in it too. The library combines paths there already, as it does round trips, but for paths nothing below 1,000 cities was measured.

### First night run

Done on 2026-12-29, 1,573 runs in 4 hours, and 89 of them repeated because the laptop was busy:

- [x] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/paths-night.sh`

| Name in the results | What it is |
|---|---|
| `base` | what the library does today, the same program without switches |
| `cores` | the same with four threads, only for paths with 10,000 cities |
| `eax`, `eax2` | EAX at any budget, `eax2` with twice as many tours, because in the trials asymmetric populations were used up long before the time was |
| `route`, `aim`, `renumber` | route kicks, kicks at the worst placed cities, new numbers, each alone |

- **Instances:** new ones, seeds 841 to 843. Uniform, clustered and circuits as coordinates. `SE` and `SC` are the first two as matrices, `smat` has random costs. `RE` and `RC` are the same cities with every way up to 20% longer, each direction on its own (`matrices.py`), because no generator here makes asymmetric clusters. The rest are the DIMACS generators.
- **Budgets:** 1 to 10 ms per city, so that the shortest time that pays off can be read off.
- **It only sorts out.** With one seed and at most three instances per kind, only clear differences count (`stilt` alone can be 0.8% off either way). Whatever looks worth it has to be measured against the limit of the spec, at most 0.02 points in the median on uniform and clustered instances, on more instances before anything is adopted. At 10,000 cities, and for asymmetric instances with 3,000, there is one instance per kind.
- **Compared with today's library only.** How far both are from the optimum stays open.
- **Not covered:** the tricks in combination, kicks and new numbers for asymmetric paths with more than 1,000 cities, and matrices above 3,000 cities.
- **The program** is `gaps-night/paths09` in `tsp-solver/bench/work/`, built from the branch with `cargo build --release` in `prototype-paths/`.

**2026-12-30, the second night run is measured.** [Results](../results/2026-12-30-eax-sizes.md).

- **Symmetric matrices:** EAX pays off up to 1,500 cities. At 2,000, random costs are 2 to 6% longer.
- **Asymmetric instances:** it pays off from 5 ms per city up to 1,500 cities.
- **Small paths with coordinates:** nothing to change.


**2026-12-30, the user decides:** EAX for matrices goes into the library: 3 ms per city for symmetric, 5 ms for asymmetric ones, both up to 1,500 cities. The limit for coordinates stays at 3 ms. At 1 ms, `solve` missed the best route between tiny far-apart clusters by up to 8% (local branch `eax-1ms`). The same kind of clusters as matrices, with 600 cities and three seeds, showed no such problem: misses of at most 2.8% near the limits, none at twice the limit.

**2026-12-30, merged.** Matrices combine tours in the library (`678e762`). A round trip over an asymmetric matrix that is only symmetric costs in disguise counts as symmetric (3 ms). The test `finds_the_best_route_between_clusters` missed once on the laptop when all tests ran at the same time, and passes alone. It depends on the clock.
