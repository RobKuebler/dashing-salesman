# Decide how to use several cores

Type: grilling
Status: resolved
Blocked by: none
Map: ../map.md

## Question

What does `threads` do, and what is its default?

- Which methods take it: `solve`, `solve_exact`, `lower_bound`, the named heuristics?
- What does a second core buy in the heuristic solve: a shorter start (candidates, city prices), independent searches, or splitting a large instance into parts?
- Are results with a fixed number of kicks still repeatable with several threads?

Comparisons with rivals use one core (map), so no speed target depends on the answer.

## Answer

Decided with the user on 2026-12-23, after prototyping it first:

1. **Version one searches in parallel** as built in the prototype: one piece of the tour per thread, and a share of each round (a quarter in the prototype) in which one thread searches the whole tour.
2. **The default for `threads` is all physical cores.** The docs say so. Rust's standard library only reports logical CPUs, so counting physical cores needs a crate or own code.
3. **Only `solve` takes `threads`** in version one. `solve_exact`, `lower_bound` and the named heuristics use one core.

Comparisons with rivals and the release check (ticket 11) use `threads=1`.

**Added with the user on 2026-12-24** ([ticket 24](24-assemble-spec.md)): `solve` splits the tour from 10,000 cities on, only for coordinates, round trips and paths. Everything else uses one core in version one.

## Findings (2026-12-23)

Code: `--threads T --serial S` in [prototype-core-search](../prototype-core-search/) (`parallel` in `main.rs`), runner `parallel.py`, raw results in `bench/work/t19.jsonl` (Git-ignored).

**What was built.** The current tour is cut into one piece per thread. Each piece is searched as a path with fixed ends, so the pieces always join back into one tour. The cuts move in each of 5 rounds. The last quarter of each round (`--serial 0.25`) is one thread searching the whole tour.

**Why the whole-tour quarter.** Without it, clustered cities get much worse than on one core: a route kick can only reconnect long edges that are in the same piece.

Excess in %, mean of 2 seeds:

| Instance | Budget | One core | 4 threads | 8 threads | 4 threads, no whole-tour quarter |
|---|---|---|---|---|---|
| E10k.0 | 10 s | 0.22 | 0.15 | 0.17 | 0.24 |
| E10k.0 | 60 s | 0.09 | 0.12 | 0.12 | |
| C10k.0 | 10 s | 0.85 | 0.74 | 0.97 | 1.21 |
| C10k.0 | 60 s | 0.46 | 0.24 | 0.46 | |
| xmc10150 | 10 s | 0.27 | 0.21 | 0.22 | 0.49 |
| xmc10150 | 60 s | 0.15 | 0.11 | 0.18 | |
| pla85900 | 10 s | 0.88 | 0.53 | 0.58 | 0.54 |
| pla85900 | 60 s | 0.46 | 0.32 | 0.35 | |
| E100k.0 | 10 s | 0.43 | 0.31 | 0.30 | 0.34 |
| E100k.0 | 60 s | 0.24 | 0.17 | 0.17 | |
| C100k.0 | 10 s | 1.23 | 0.99 | 0.84 | 1.58 |
| C100k.0 | 60 s | 0.67 | 0.63 | 0.62 | |

- 4 threads make about 4 times the kicks (6 times on pla85900). 8 threads make more kicks but are no better in quality.
- Pieces on one core are about as good as today's search (1 seed), so the gain comes from the threads.
- Setup (candidates and city prices) still uses one core: up to 5.6 s at 100,000 cities.

**Limits.** The quarter was picked from a few runs on three of these benchmark instances, not on generated ones. Two seeds. Not measured: peak memory, `lower_bound` and exact solve in parallel, under 10,000 cities. Repeatability with a fixed number of kicks should hold for a given thread count, since each piece has its own seed, but was not tested.

The prototype's `selftest` panics with "undo record too small" (`tour.rs:299`, two-level list, not used in version one), also on the committed code.
