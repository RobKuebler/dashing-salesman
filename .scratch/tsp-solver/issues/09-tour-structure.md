# Compare array and two-level list, and measure conversion

Type: prototype
Status: resolved
Blocked by: 07
Map: ../map.md

## Question

Is a two-level list worth having in version one, and how much slower are asymmetric instances?

- Find the size at which the two-level list overtakes the array, inside the real search.
- Verify that asymmetric support adds no overhead to the plain symmetric path.
- Report the slowdown from conversion. Conversion is already decided; the number is for the spec.

From ticket 07:

- The search evaluates a move fully before writing, so only accepted moves, kicks and undos touch the tour. Writing still takes about 50% of the time at 10,000 cities and about 70% at 100,000.
- linkern is ahead above 85,000 cities, which makes this comparison matter more.
- Ticket 14 may replace conversion. If it does, the slowdown from conversion no longer needs reporting.

From ticket 13:

- With prices the search is level with or ahead of linkern on the 100,000-city instances, but still clearly behind on pla85900 (0.48% against 0.22% at 60 s). Measure there first.
- Searching one region at a time on a small array gave more kicks, but only helped uniform cities; on clustered and circuit instances it was far worse.

From ticket 15:

- Use the search with route kicks. They rewrite long stretches of the array, so they may favour a two-level list. On pla85900 they more than halve the local kicks and cost quality (0.48% to 0.60% at 60 s).

## Answer

Decided with the user on 2026-12-23: **version one uses the array only.** The two-level list gives no clear gain at the sizes the solver is tuned for. It would be about twice as fast at 1 million uniform cities; that is given up for now.

- **The seam stays, but changes:** `next`, `prev`, positions, one call that applies a whole move, and undo. `between` and `reverse` are dropped. A list can be added behind it later.
- **The array must write whole stretches at once, and the long edges for route kicks must be kept up to date, not rescanned.** Together this gave 2.2 times the local kicks on pla85900.
- **Asymmetric support costs symmetric solves nothing,** as long as the lock checks are resolved at compile time.
- **Conversion costs more than 30 times the time** for equal quality on five of six test matrices. Whether to keep it is ticket 14.

## Findings (2026-12-23)

Code: [prototype-core-search](../prototype-core-search/), both structures in `tour.rs`, `--list 1` picks the two-level list. Scripts: `structure.py`, `conversion.py`. Runs and tours of the quality check are in `bench/work/t09/` (Git-ignored).

**The array was slow for two avoidable reasons.** Fixing them matters more than the choice of structure. Kicks per second at 12 s, one seed, with route kicks:

| Instance | Before, local / route | After, local / route |
|---|---|---|
| pla85900 | 2,848 / 1,508 | 6,330 / 6,617 |
| C10000.11 | 6,236 / 1,881 | 6,488 / 2,597 |
| E100000.11 | 8,398 / 0 | 15,184 / 0 |
| E10000.11 | 16,628 / 0 | 20,033 / 0 |

- Writing whole stretches at once instead of city by city. Without route kicks this gives 1.7x the kicks on pla85900, 1.8x on E100000.11, 1.2x on E10000.11 and 1.07x on C10000.11.
- Keeping the list of long edges up to date instead of rescanning all cities. The rescan took 40% of the search time on pla85900.

**List against array:** both were made to follow exactly the same search path (same final tour), so only the time differs. Speed of the list relative to the array, above 1 means faster (1 or 2 seeds; best list setting per instance). To be repeatable these runs do one route kick per local kick, more than the 60% time cap allows, which favours neither structure on uniform cities but weighs down the clustered column:

| Cities | Uniform | Clustered | Circuit |
|---|---|---|---|
| 10,000 | 0.87 | 0.86 | - |
| 30,000 | 0.91 | 0.88 | 0.91 |
| 80,000 to 100,000 | 1.15 | 0.95 | 0.98 (generated), 1.16 (pla85900) |
| 300,000 | 1.62 | - | - |
| 1,000,000 | 2.04 (2.49 without route kicks) | 1.12 (1.83 without) | - |

Without route kicks the smaller sizes look the same: 0.88 at 10,000 cities (uniform and clustered), 1.07 and 0.98 at 100,000, 1.01 on the generated 80,000-city circuit, 1.18 on pla85900.

- The list makes long writes about 3x cheaper (0.53 to 0.19 s of 1.5 s on pla85900) but every `next`, `prev` and position lookup dearer.
- At 1 million uniform cities the first descent falls from 4.2 to 1.6 s.
- It is about 250 lines of intricate code, against about 50 for the array.

Tour quality at 60 s, % above the best known tour, two seeds each, run back to back on three cores:

| Instance | Before | Array, fixed | List | Array, fixed, 120 s |
|---|---|---|---|---|
| pla85900 | 0.57 / 0.59 | 0.42 / 0.51 | 0.46 / 0.47 | 0.46 / 0.47 |
| E100k.0 | 0.25 / 0.27 | 0.22 / 0.25 | 0.23 / 0.23 | - |
| C100k.0 | 0.85 / 0.69 | 0.74 / 0.65 | 0.69 / 0.71 | - |

- Array and list are level in quality on these three. At 10,000 to 30,000 cities the list is 9 to 14% slower; quality was not compared there.
- Route kicks no longer clearly hurt pla85900 (without them 0.45 / 0.43).
- No measurable gain on pla85900 from twice the time (2 seeds, and the 60 s runs alone differ by 0.09). linkern reaches 0.22 at 60 s.
- On C100k.0 the fixed array made fewer local kicks in 60 s (about 278,000 against 343,000) without losing quality. Cause unknown; on C100000.11 at 14 s it made about 30% more local and twice as many route kicks (2 seeds).

**The seam:** a search that evaluates first needs `next`, `prev`, a position to compare (and the city at a position, or sorted pairs of both, for kicks), one call that applies a whole exchange of up to 4 edges, and undo. It needs neither `between` nor `reverse`, which the map names. With `reverse`, the array would have to write a move in several steps instead of one.

**Asymmetric support costs the symmetric path nothing.** With all lock checks deleted, 275 of 276 compiled search functions for plain symmetric instances are identical apart from addresses; the other one swaps two registers.

**Conversion costs more than a factor of 30 in time.** On five of six symmetric matrices, 0.3 s of direct search beats 10 s on the converted instance. Kicks per second are about the same (0.9x to 1.1x); each kick achieves far less. Median % above the best tour seen, 3 seeds:

| Instance | Direct, 0.03 / 0.1 / 0.3 / 3 s | Converted, 10 s | Same, starting temperature doubled |
|---|---|---|---|
| E1000.11 | 0.58 / 0.44 / 0.16 / 0.05 | 0.25 | 0.28 |
| E1000.12 | 0.82 / 0.56 / 0.22 / 0.03 | 0.62 | 0.46 |
| E3000.11 | 0.99 / 0.58 / 0.36 / 0.01 | 1.03 | 0.74 |
| E3000.12 | 1.07 / 0.42 / 0.25 / 0.03 | 0.57 | 0.45 |
| C3000.11 | 2.01 / 0.68 / 0.14 / 0.10 | 2.38 | 2.24 |
| C3000.12 | 1.86 / 1.35 / 0.97 / 0.55 | 0.44 | 0.17 |

On C3000.12 the converted instance does better instead; not explained. The temperature is scaled by the mean edge, and half the edges of a converted instance are locked at cost 0, so the prototype starts them at half the intended temperature. Correcting that helps a little. Both sides use the cheapest 8 candidates and no prices.

Caveats:

- The self-test covers the list with tiny blocks (9,600 runs for each of three block sizes, with converted instances and longer moves), always against the array's tour.
- Block size and in-place threshold were tuned on generated instances only: 1,024 cities and 3,000 above 30,000 cities, 512 below.
- The 300,000 and 1 million runs are without prices. At 1 million cities, computing prices needs more than the 1.5 GB cap.
- Route kicks look through all long edges every time. On 1 million clustered cities this takes most of the time (4,000 local plus route kicks take 8.6 s, 20,000 local kicks alone 5.5 s).
- The benchmark table in `bench/results.md` was not rerun with the fixed array.
