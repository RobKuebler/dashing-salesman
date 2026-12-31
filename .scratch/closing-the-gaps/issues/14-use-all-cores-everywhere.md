# 14: Use all cores for every instance

**What to build:** `solve` uses all cores for small instances and matrices too, not only for coordinates from 10,000 cities on.

**Blocked by:** 13 (its first run is the "before"; nothing may build or test while it measures)

**Status:** resolved

**Outdated since 2026-12-31:** [ticket 17](17-cross-the-kicked-tours.md) replaced the ways described here with one search for all instances.

- [x] **Too little time to combine tours:** every thread kicks a copy of the tour after the first local search, with its own random numbers and the full time budget. The best tour wins. The threads share nothing ("independent" in ticket 10).
- [x] **Enough time to combine tours:** the threads combine them together, as from 10,000 cities on today.
- [x] Both also for paths, and for symmetric and asymmetric matrices.
- [x] From 10,000 cities with coordinates, everything stays as it is. `threads=1` still uses one core.
- [x] `docs/`, the docstrings in Rust and Python, and the tests say what happens now.
- [x] Measured with `libraries.py`: `solve` with one and with four threads, against fast-tsp with one and four.
- [x] Measured for matrices and paths before the merge: four threads are not worse than one.

## Why

**2026-12-30, the user decides:** always use all cores in some way, none should be idle. This replaces the decision of 2026-12-29 in ticket 10 to leave it as it is.

## What is known

- Below 3 ms per city, independent searches gained 0.12% at 1,000 cities and 0.04% at 3,000 ([results](../results/2026-12-28-cores.md)). Sharing the best tour was rarely better. Less than 1 ms per city was not measured, and fast-tsp gains most there.
- Combining on four cores gained at most 0.01% from 3 ms per city on, at 1,000 and 3,000 cities ([results](../results/2026-12-30-eax-cores.md)).
- So the gain should be largest for very short budgets.

## What to watch out for

- **Steps 1 to 5 stay on one core.** With 0.2 s for 4,461 cities they may take most of the time, and then more cores cannot help much. If so, the first local search is the next thing to spread.
- **Tiny instances:** each generation starts new threads. With 15 to 200 cities that may cost more than it gains.
- **Many solves at once:** someone who already runs one `solve` per core now gets too many threads. The docs should tell them to pass `threads=1`.
- **Speed per core** falls when all four work, because the clock slows down and they share the cache.

## Comments

**2026-12-30, built, reviewed and measured.** [Results](../results/2026-12-30-all-cores.md).

- **Four threads are not worse than one** in any median, for coordinates, matrices and paths.
- **fast-tsp with four threads is still ahead** on pcb3038 at 0.2 and 2 s and on fnl4461 at 2 and 10 s. `solve` is ahead on pr1002 at 0.2 s and pcb3038 at 10 s.
- **Not more threads than logical cores** below 10,000 cities and for matrices, because each one has a whole tour.
- **Not measured:** how much of a short budget the first steps take on one core, and whether sharing the best tour would help below 1 ms per city.
