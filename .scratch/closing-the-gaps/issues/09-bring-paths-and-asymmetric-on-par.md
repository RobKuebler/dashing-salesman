# 09: Paths and asymmetric instances on par with symmetric round trips

**What to build:** Every trick that helps symmetric round trips is checked for paths and asymmetric instances, and adopted where it gains something.

**Blocked by:** 06 (decides what EAX looks like in `solve`)

**Status:** ready-for-agent

- [ ] Every trick has a verdict for paths and for asymmetric instances: already used, adopted, or not possible or not worth it, with the reason.
- [ ] A prototype and a measurement before anything goes into the library, on generated instances. The user decides what is adopted.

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

**2026-12-29, the prototype and the night script are ready. Nothing is measured yet, and the library on `main` is unchanged.**

### Verdicts so far

"Measure" means built behind a switch, the night run decides.

| Trick | Paths with coordinates | Symmetric matrices | Asymmetric |
|---|---|---|---|
| Candidate set, greedy start, local search, local kicks | used | used | used in their own form |
| City prices | used | not worth it: no gain, and C3000.11 got far worse ([design ticket 14](../../tsp-solver/issues/14-asymmetric-search.md)) | used without reversals. With them only where cities have large costs of their own, for the same reason |
| Route kicks | used | measure | measure, also without reversals |
| Kicks at the worst placed cities | used | measure | measure |
| New city numbers | used (Hilbert curve) | measure, along a greedy tour instead | measure, the same |
| Several cores | used from 10,000 cities on. Below that as for round trips: too little gain (ticket 10) | not worth it, see below | not worth it, see below |
| EAX | measure | measure | measure |

**Several cores for matrices:** `solve` uses them only from 10,000 cities on, because below that they gained at most 0.12% (ticket 10, for coordinates). A matrix of that size needs 800 MB, twice that for asymmetric instances. This is a judgement from those numbers, not a measurement.

### What is built

On the branch `gaps-t09-paths-asymmetric`, because the changes sit in the middle of the library's search. With all switches off, it searches exactly like `main`: the trips of 504 random instances of every kind and endpoint mode are the same with a fixed number of kicks. The switches are environment variables and have to go before a merge. `prototype-paths/` on the branch runs it on a file, and lists them.

- **EAX for paths and symmetric matrices** needed little: a random start has to contain the locked edge, and merging subtours must not cut it. Everything else only touches edges that the parents do not share.
- **EAX for asymmetric instances:** the crossover sees every city as two halves, one to enter and one to leave, with a locked edge between them. That is a symmetric instance, and any exchange that keeps the locked edges keeps the direction of every arc. So nothing gets reversed, and the crossover stayed as it is. The first tours come from the asymmetric search that the library picks for the matrix.
- **Route kicks without reversals** need at least three long arcs, because two can only be joined as they were.
- **Not included:** cutting a matrix into pieces, and EAX on several cores (ticket 11).

**First impression only,** one run of 4 s each with 1,000 cities: EAX was shorter for a clustered path, a clustered symmetric matrix, streets and stilt cranes, and level on `shop`. On random asymmetric costs (`amat`) it was 0.7% longer.

### Night run

About 5 hours (1,573 runs), when the user says so:

- [ ] `bash /home/robert/Projects/dashing-salesman/.scratch/closing-the-gaps/paths-night.sh`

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
