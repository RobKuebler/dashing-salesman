# 14: Use all cores for every instance

**What to build:** `solve` uses all cores for small instances and matrices too, not only for coordinates from 10,000 cities on.

**Blocked by:** 13 (its first run is the "before"; nothing may build or test while it measures)

**Status:** ready-for-agent

- [ ] **Too little time to combine tours:** every thread kicks a copy of the tour after the first local search, with its own random numbers and the full time budget. The best tour wins. The threads share nothing ("independent" in ticket 10).
- [ ] **Enough time to combine tours:** the threads combine them together, as from 10,000 cities on today.
- [ ] Both also for paths, and for symmetric and asymmetric matrices.
- [ ] From 10,000 cities with coordinates, everything stays as it is. `threads=1` still uses one core.
- [ ] `docs/`, the docstrings in Rust and Python, and the tests say what happens now.
- [ ] Measured with `libraries.py`: `solve` with one and with four threads, against fast-tsp with one and four.
- [ ] Measured for matrices and paths before the merge: four threads are not worse than one.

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
