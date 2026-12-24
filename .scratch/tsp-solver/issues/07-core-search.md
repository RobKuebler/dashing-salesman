# Prototype the core search

Type: prototype
Status: resolved
Blocked by: 02, 05
Map: ../map.md

## Question

Which search should the spec commit to, and how good is it at fixed time budgets?

- Tune for symmetric round trips first. Moves needed by converted instances must not dictate the symmetric move set.
- Locked edges are also used by fixed endpoints on symmetric instances, so lock checks must compile out of the plain path too.
- Compare starting tours: nearest city, greedy insertion, k-regret insertion, and whatever ticket 02 recommends.

From ticket 02:

- Decide whether a move is evaluated fully before it is written to the tour. This determines how much the tour structure matters, so settle it here, before ticket 09.
- Test uniform and clustered instances. Include greedy edge matching as a starting tour.

From ticket 05:

- Check that `f64` costs and `f64` matrices are fast enough, and choose the tolerance on gains. It must scale with the instance's costs.
- Choose the candidate list length, and whether a smarter selection than the cheapest few pays off for matrices. Measure the scan at 10,000 cities.
- For converted instances, read costs from the original matrix through an index mapping. Never store the matrix with twice the cities (3.2 GB instead of 800 MB at 10,000 cities).

From ticket 06:

- `bench/bench.py` has the scorer, instances and rival results; add the prototype there as another solver.
- Tune on generated instances, not on the ones in ticket 06.
- Give clustered instances real weight: linkern stalls there (1.26% on C10k.0 after 60 s, LKH 0.13%), so it is the clearest room for improvement on chained Lin-Kernighan.

## Answer

Decided with the user on 2026-12-22. Code: [prototype-core-search](../prototype-core-search/) (throwaway). All runs: [bench/results.md](../bench/results.md), solver `proto`.

**The spec commits to this basic design. It is about as good as linkern and does not beat LKH**, so closing that gap is ticket 13, and asymmetric instances are ticket 14.

The design:

- **Moves:** exchange up to 4 edges in sequence, first improvement, trying 8, 8 and 3 candidates at successive levels. A move is evaluated fully, from positions alone, before anything is written to the tour.
- **Tour:** an array with positions. An accepted move rewrites everything except its longest segment. Cities are renumbered along a Hilbert curve first, which gave about 40 to 45% more kicks.
- **Candidate set:** 8 per city. With coordinates, 2 per quadrant, filled up with the nearest. For a symmetric matrix, a spread-out selection that needs no coordinates, instead of the cheapest 8.
- **Start:** greedy edge matching.
- **Kicks:** a local double bridge whose 4 cuts come from short random walks (15 steps) on the candidate graph. A kick that is not accepted is undone from a log.
- **Acceptance:** slightly worse tours are accepted early on; the temperature starts at 0.3 and falls linearly to 0 over the time budget.
- **Numbers:** `f64` for coordinates, costs and matrices. `f32` and `u16` gave no speedup.
- **Tolerance on gains:** 1e-7 times the mean edge cost of the starting tour.

Results, median % above the optimal or best known tour (LKH with large-instance settings):

| Instance | Budget | Prototype | LKH | linkern | fast-tsp |
|---|---|---|---|---|---|
| pcb3038 | 1 / 10 / 60 s | 0.27 / 0.16 / 0.03 | 0.09 / 0.01 / 0.00 | 0.27 / 0.07 / 0.02 | 0.28 / 0.07 / 0.00 |
| fnl4461 | 1 / 10 / 60 s | 0.31 / 0.11 / 0.05 | 0.05 / 0.01 / 0.00 | 0.21 / 0.10 / 0.07 | 0.37 / 0.06 / 0.05 |
| xmc10150 | 1 / 10 / 60 s | 1.39 / 0.76 / 0.59 | 1.63 / 0.10 / 0.05 | 0.67 / 0.37 / 0.27 | 0.61 / 0.17 / 0.10 |
| E10k.0 | 1 / 10 / 60 s | 0.59 / 0.21 / 0.11 | 1.29 / 0.09 / 0.02 | 0.49 / 0.23 / 0.14 | - |
| C10k.0 | 1 / 10 / 60 s | 2.30 / 1.54 / 0.79 | 8.44 / 0.48 / 0.13 | 2.19 / 1.37 / 1.26 | - |
| d18512 | 1 / 10 / 60 s | 0.73 / 0.25 / 0.12 | no tour / 0.13 / 0.06 | 0.52 / 0.18 / 0.11 | 1.40 / 0.41 / 0.09 |
| pla85900 | 10 / 60 / 300 s | 1.02 / 0.57 / 0.34 | 1.40 / 0.22 / 0.12 | 0.34 / 0.22 / 0.14 | - |
| E100k.0 | 10 / 60 / 300 s | 0.87 / 0.41 / 0.22 | 1.01 / 0.21 / 0.18 | 0.56 / 0.26 / 0.17 | - |
| C100k.0 | 10 / 60 / 300 s | 2.54 / 1.50 / 1.15 | 6.11 / 1.04 / 0.58 | 2.25 / 1.34 / 0.97 | - |

Asymmetric instances at 10 s, solved as converted instances:

| Instance | Prototype | LKH | OR-Tools |
|---|---|---|---|
| ftv170 | 0.33 | 0.00 | 13.36 |
| rbg443 | 0.00 | 0.00 | 1.32 |
| rtilt1000.20 | 28.36 | 0.95 | 12.27 |
| disk1000.20 | 3.16 | 0.01 | 113.67 |
| shop1000.20 | 14.08 | no tour | 12.67 |
| super1000.20 | 0.40 | 0.00 | 9.80 |

Why these choices (tuned on separate generated instances):

- **Evaluate first beat write as you go.** The second search undid about 99% of the cities it wrote. On 100,000 cities at 10 s it was 5.9% (uniform) and 10.1% (clustered) above the reference, against 0.67% and 0.97%.
- **Clustered instances** need quadrant candidates, first levels that try the whole candidate list, and random-walk kicks.
- **Deeper moves** (5 edges and more) cost more kicks than they were worth in this implementation.
- **Starting tour:** none gave a consistently better final tour at equal search time (3,000 cities, 3 s). At 10,000 cities greedy edge matching and nearest city take about 4 ms, 2-regret insertion 2.5 to 2.9 s, cheapest insertion 28 s or more.
- **Matrix candidates at 10,000 cities:** scanning for the cheapest 8 takes about 0.18 s, the spread-out selection about 0.64 s in total. On a clustered instance the final tour went from 5.1% to 0.52% above the reference; uniform did not change.

Caveats:

- Tuning mostly used 1 to 3 seeds, and the 300 s results are single runs.
- The write-as-you-go search was a simple version, so this does not show that linkern's approach is worse.
- C10k.0 at 60 s varied from 0.40 to 1.41 between seeds.
- The prototype is a portable build; LKH and linkern were compiled for this CPU.
- Locked edges were exercised only through converted instances. Endpoint modes were not tested.
