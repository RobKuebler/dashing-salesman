# Test the default solve with fixed and free ends

Type: prototype
Status: resolved
Blocked by: 07
Map: ../map.md

## Question

Do locked edges plus a dummy city work for all endpoint modes in the default heuristic solve, and what has to change in the search?

The map names this only as an idea, and no prototype has run an endpoint mode. From ticket 12:

- All edges of a dummy city cost nothing, so "the cheapest few" is meaningless as its candidate set, and it is a candidate for every city. What should its candidates be?
- Greedy edge matching would take those free edges first and fix the ends at random. Ticket 12 builds a path directly instead; check that this works as the start here.
- Do city prices, quadrant candidates, kicks and route kicks still work with a dummy city that has no coordinates?
- How much worse is a path than a round trip at the same time budget? Compare against LKH, and against brute force on tiny instances.

Symmetric instances first; asymmetric ones depend on ticket 14. Plain round trips must not get slower. The exact solve has the same question in ticket 16.

From ticket 10: up to 11 cities, `solve` uses the exact solve instead, so this search starts at 12 cities. Check that it works from there on. A fixed end with a free start is rejected, so it needs no support. (Since then, ticket 16 decided on dynamic programming up to 14 cities, so this search starts at 15.)

## Answer

Decided with the user on 2026-12-23: the proposal, plus path modes in the release check (point 10).

**Yes: a locked edge and a dummy city carry all endpoint modes in the default solve, for symmetric instances and for the asymmetric search with reversals. The asymmetric search without reversals needs neither: there each mode is a round trip on a changed matrix.**

1. **Symmetric, and asymmetric with reversals:** fixed start and end get a locked edge; a free end gets a dummy city, locked to the start if that is fixed. Compiled separately, so round trips do not pay.
2. **Asymmetric without reversals:** two fixed ends are merged into one city; for a free end the way back into the start costs nothing; two free ends get a dummy city of zeros. No lock checks.
3. **The dummy city's candidates:** its own row holds the 8 cities with the smallest alpha, and every city gets it as a candidate in place of its dearest one. Without city prices, its row holds the cities whose second cheapest edge is dearest.
4. **City prices** include the dummy city. It starts at the longest edge of the tree over the real cities, and its rise per round is capped.
5. **Start:** greedy edge matching stops at one path, then the dummy city closes it.
6. **Kicks** never walk through the dummy city. Route kicks need no change.
7. **From 12 cities on** it works in all modes; `solve` needs it from 15 on (ticket 16). The same code serves round trips.
8. **Quality:** paths are about as good as round trips for the same time budget. The exception are single clustered instances with a fixed start, where the search gets trapped (ticket 15).
9. **All cities in one place:** the spec needs the fix for this case, because computing city prices never ends otherwise.
10. **Release check:** ticket 11's gate also covers the three path modes, on one uniform and one clustered instance.

**What speaks against it**

- Two encodings instead of one. Lock and dummy city would do for both asymmetric searches, but the search without reversals would then need lock checks. The changed matrix costs about 10 lines.
- Clustered instances with fixed ends can end 1.5% off for nearly every seed. It is the known trap, but users with fixed ends will meet it as well.
- Round trips measured 0.3 to 1.8% slower although the search code is the same. The cause is not proven; code placement in memory is likely. Accepted; the release check of ticket 11 watches it.
- On asymmetric matrices of 12 to 14 cities, ticket 14's rule misses the optimum in 5 to 13% of the cases, round trips included. Ticket 16 therefore uses dynamic programming up to 14 cities. At 15 to 60 cities the rule misses in 27% of the paths; trying both searches (ticket 25) in 3% ([ticket 26](26-mix-endpoint-modes.md)).

## Assumptions

- Ticket 14's proposal (no conversion, two searches on the original matrix, a rule that picks one) was used as a working assumption. The user has confirmed it since.
- The user was away, so small choices were made without asking.
- Fixed ends are the first and last city of the file, which are far apart in the order but otherwise random.

## Findings (2026-12-23)

Code: [prototype-core-search](../prototype-core-search/): `Path`, `path()`, `ends()` and `atsp_path()` in `main.rs`, `add_dummy()` and small changes to `prices()` and `greedy()` in `geo.rs`. Scripts, instances and runs: `bench/work/t17/` (Git-ignored), `run17.py` rescores every path from the instance file.

### Correct in all modes, from 12 cities on

`proto pathtest`: 48 random instances (40 of them with 12 to 14 cities, 8 with 60 to 99), whole-number costs, with duplicates, clusters and random matrices. Every move is checked against a full rescore, every result up to 14 cities against dynamic programming on the original costs. 2,000 kicks per solve.

Optima missed, of 40 per cell, and the worst miss:

| Search | Round trip | Fixed start and end | Fixed start | Both ends free |
|---|---|---|---|---|
| Symmetric: five variants from coordinates, one from a matrix | 0 (two variants run) | 0 in each | 0 in each | 0 in each |
| Asymmetric, no reversals, with prices | - | 0 | 0 | 1 (0.1%) |
| Asymmetric, with reversals | - | 2 (1.3%) | 3 (4.0%) | 5 (13.7%) |
| Asymmetric, ticket 14's rule picks one | **5 (3.9%)** | 2 (1.3%) | 2 (5.6%) | 3 (6.7%) |

- **The misses belong to ticket 14's search with reversals, not to the endpoint modes:** round trips miss as often. The search without reversals almost always finds the optimum at 12 to 14 cities, so there the rule must have picked the wrong one. The single misses were not traced.
- Cities on a line give the right cost in all modes (checked by hand).
- **Bug found, older than this ticket:** if all cities are in the same place, computing city prices never ends (the mean edge is 0). The binary from before this ticket hangs on a round trip as well. Fixed in `geo.rs` (`prices`) with one line; 12, 13 and 40 such cities now work in all four modes.

### How each mode becomes a round trip

| Mode | Symmetric, and asymmetric with reversals | Asymmetric without reversals |
|---|---|---|
| Fixed start and end | Locked edge between the two | One city less: start and end merge into a city that is left like the start and entered like the end |
| Fixed start, free end | Dummy city, locked to the start | The way back into the start costs nothing; no extra city |
| Both ends free | Dummy city | Dummy city: one row and one column of zeros |

- **The right column needs no lock checks and no change to the search at all,** only another matrix, because a search that never reverses always meets the merged city from the correct side. This replaces both ideas from ticket 14 (forbidden arcs, and pricing a dummy city by the assignment; the assignment prices the zeros without special rules).
- Merging does not work where stretches can be reversed: the merged city's average costs describe neither of its two ends. There the lock stays, and its edge is made so much cheaper in the direction end to start that every tour is counted in the right direction.
- The locked edge keeps its cost inside the search, and the constant is subtracted at the end. So the distance function needs no branch for it.

### The dummy city's candidates (symmetric, coordinates)

14 generated instances of 1,000 cities (6 uniform, 8 clustered), 0.3 s, 3 or 4 seeds, 46 pairs of runs per row. Compared with the best variant, on the same instance and seed; positive is worse:

| Variant | Fixed start, free end | Both ends free |
|---|---|---|
| **Every city may be joined to the dummy city, in place of its dearest candidate** | 0.133% above the best path seen | 0.095% |
| Only cities where alpha ranks the dummy city among the best five | +0.024 +- 0.027 | +0.095 +- 0.066 |
| No city; the dummy city only has its own row of 8 | +0.054 +- 0.034 | +0.046 +- 0.044 |
| Every city, and the random walks of the kicks may pass through it | +0.035 +- 0.026 | +0.040 +- 0.016 |
| Every city, and 2% of the kicks begin at the dummy city | +0.034 +- 0.038 | -0.001 +- 0.023 |

- **The choice hardly matters.** The first row is the simplest rule and was never clearly beaten, so it is the default now. It is also what ticket 05 had assumed.
- The dummy city's own row holds the 8 cities with the smallest alpha.
- **Kicks must not walk through the dummy city.** That cuts the kicks per second from about 20,000 to 5,000, because a kick then spans the whole path instead of staying local.
- **Route kicks** work unchanged. Excluding the dummy city's edges from the long ones made no clear difference (-0.07 +- 0.04 and -0.21 +- 0.18, 16 pairs).
- **Quadrant candidates** are chosen among the real cities only; the dummy city is added afterwards, so it needs no coordinates.
- **Without city prices** (4 instances, 3 seeds), paths are 0.10 worse, as expected from round trips. There the dummy city's own price (0 or one mean edge), its row and the start made no clear difference; only walks through it hurt (+0.05 +- 0.06 and +0.20 +- 0.09).

### City prices

They work, with two changes in the ascent, both only compiled in when there is a dummy city:

- At price 0 all its edges are free, so the first tree would join it to every city, and its price would then jump too high to come back. It starts at the longest edge of the tree over the real cities instead, and its rise per round is capped.
- A locked edge is put into the tree first.

After that its edges cost "price of the city plus price of the dummy city", so its candidates have a meaningful order: cheap for cities whose price says they are hard to join twice.

### Start

Greedy edge matching that stops at one path and then adds the dummy city works, in all modes. The start is 10% (both free) and 11% (fixed start) above the best path, against 16% and 13% if the dummy city takes part in the matching. **After 0.3 s of search, little of that is left:** the dummy city in the matching is +0.07 +- 0.04 (fixed start) and +0.04 +- 0.02 (both free) worse over 30 pairs, and it was better in 16 pairs of an earlier variant. So building the path directly is right, but not critical for the default solve.

### A path against a round trip, and against LKH

Six instances made only for this comparison (four of 1,000 cities, E2000.3 and C2000.3; half uniform, half clustered). Mean and largest % above the best of all runs, LKH's included:

| | Round trip | Fixed start and end | Fixed start | Both ends free |
|---|---|---|---|---|
| Prototype, 1 s (3 seeds) | 0.07 (0.25) | 0.31 (1.56) | 0.12 (0.31) | 0.07 (0.23) |
| Prototype, 3 s (2 seeds) | 0.04 (0.14) | 0.17 (1.50) | 0.11 (0.88) | 0.04 (0.16) |
| LKH, 3 s (2 seeds) | 1.18 (7.91) | 0.60 (2.77) | 4 of 12 runs without a path | 6 of 12 without a path |
| LKH, 10 s, E2000.3 and C2000.3 (1 seed) | 0.02 (0.03) | 0.01 (0.01) | 0.20 (0.39) | 0.00 (0.00) |

- **On uniform cities all modes are level** (3 s: 0.06, 0.05, 0.05 and 0.06). On clustered cities, both ends free is level with the round trip (0.03 and 0.02), while the two modes with a fixed start are pulled up by single trapped runs: 0.29 and 0.18 on average, but 0.05 in the median. See the next section.
- **Against LKH at 3 s and 1,000 cities:** level within 0.05 for round trips and two fixed ends (LKH 0.01, prototype 0.02 and 0.04). With a dummy city LKH is perfect on the two uniform instances and clearly worse on the two clustered ones (0.47 and 1.49 on average, no path in 2 of 4 runs with both ends free), where the prototype has 0.26 and 0.03.
- **At 2,000 cities LKH needs more than 3 s:** no path at all with a dummy city, and round trips 0.9 to 7.9% off. At 10 s it is slightly ahead of the prototype at 3 s, except on C2000.3 with a fixed start (0.39). The prototype was not run for 10 s there.
- LKH gets the dummy city as a full matrix with a row of zeros, because I found no way to combine it with coordinates in LKH 2. Round trips and two fixed ends use coordinates.
- LKH and the prototype reach exactly the same best cost in 12 combinations of instance and mode, at least two in every mode. That is an independent check of the encoding.

**10,000 cities** (E10000.12 and C10000.12, 5 s, 2 seeds), mean % above the best known: round trip 0.25 (reference: LKH, 60 s), fixed start and end 0.12, fixed start 0.12, both free 0.12. The paths have only my own runs of up to 20 s as reference, so their true loss is larger; what the numbers show is that no path mode falls apart at this size. The choice of candidates for the dummy city makes no measurable difference here either.

### Fixed ends can be trapped in a wrong route between clusters

On C2000.3 with fixed ends 0 and 1999, **8 of 9 runs end 1.5% above the best path**, at 1 s and at 3 s. To see whether that is typical, 12 pairs of ends on four clustered instances, 4 seeds, 1 s:

| | Runs more than 0.3% above the best |
|---|---|
| Fixed start and end, default starting temperature | 6 of 48: all 4 on that pair, 1 each on two others |
| Fixed start and end, starting temperature 1 | 1 of 48, and 2 of 8 further runs on that pair |

- **So it is the trap from ticket 15, tied to single instances, not a flaw of the locked edge.** A round trip on the same cities was caught once too (1.6% off, starting temperature 1).
- A hotter start frees most runs on that pair, but does not help in general: on the six comparison instances it made no difference beyond noise (round trip +0.11 +- 0.12, fixed start +0.05 +- 0.06, both free 0.00 +- 0.02, 12 pairs each). No change proposed. (The rule in `bench.py` gives 0.1 for 1 s at these sizes.)

### Asymmetric instances

Ticket 14's eight tuning families, 1,000 cities, seed 21, 1 s, **one run each**, mean % above the best seen in any run (LKH at 5 s included where it returned one):

| Search | Round trip | Fixed start and end | Fixed start | Both ends free |
|---|---|---|---|---|
| Ticket 14's rule | 0.45 | 0.47 | 0.33 | 0.44 |
| The same without amat | 0.14 | 0.16 | 0.13 | 0.13 |
| Always without reversals | - | 0.88 | 0.42 | 0.76 |

- **Paths are about as good as round trips.** The mean is dominated by amat, which is 1.8 to 2.7% off in all four modes; ticket 14 found the same for round trips.
- The merged matrix works: disk, shop and super are within 0.04% in every mode, with no change to the search.
- The rule decides on the changed matrix and picked reversals for rtilt, stilt and coin only (seen from the number of kicks), as for round trips. The other search costs about what ticket 14 found (rtilt without reversals 0.8 to 1.8%, crane with reversals 2.2 to 3.2%).
- LKH at 5 s returned nothing on rtilt in any mode.
- Not run: the real matrices, a second seed, more than 1,000 cities, and symmetric matrices beyond the correctness test.

### Round trips do not get slower

Old binary (`proto-baseline`) against the new one, same number of kicks, fastest of three runs in turn. Both end with the same tour in every case.

| Case | Time |
|---|---|
| E10000.11, prices | +1.8% |
| C10000.11, prices and route kicks | +1.1% |
| E3000.11 as a matrix | +0.3% |
| disk1000.21, asymmetric | +0.4% |

- The code for paths is compiled separately. Of 472 compiled search functions of the old binary, 414 have exactly the same instructions in the new one, apart from addresses and offsets. The rest are the final check (`verify`, 1 to 3 instructions more), setting up the search, list upkeep of route kicks and a few variants that these cases do not use, and 12 that no longer appear under their own name.
- **The small differences all point the same way,** and on the two coordinate instances they exceed the old binary's own spread (about 1%). The likely cause is where the code and the settings end up in memory, since the search itself has the same instructions. Not proven.

### What had to change in the search

About 80 lines, plus about 60 for turning modes into round trips and back, and 50 for the test:

1. A cost type for paths that answers 0 for the dummy city and knows one locked edge, resolved at compile time.
2. Candidate rows are built for the real cities; the dummy city is added afterwards.
3. The price ascent starts the dummy city at a sensible price and puts the locked edge into the tree first.
4. Greedy edge matching leaves the dummy city out until one path is left.
5. Random walks of the kicks skip the dummy city.
6. With reversals on asymmetric costs, the prices that ticket 14 takes out of the direction differences must stay in: at the two ends of a path they do not cancel out.

Moves, tour, undo, acceptance and route kicks are unchanged.

### Not measured, and caveats

- Rows were not added to `bench/results.md`: all runs are on generated or tuning instances, not on the benchmark ones. They are in `bench/work/t17/runs.jsonl` and `trap.jsonl` (1,428 runs).
- Generated instances only, no real layouts; nothing above 10,000 cities; the two-level list was not run with a dummy city.
- The candidate variants were chosen on 14 instances at 0.3 s, where the differences are close to noise.
- Fixed ends were random cities. Ends that lie next to each other, or at the rim, were not looked at separately.
- **Lock:** two entries of mine are in `lockwatch.log` (16:50:18 and 16:53:53). Both are the report script, about 1 s each, no solver. It takes the lock itself since then. A debugging run without a time limit also held the lock for about two minutes from 16:11 (the hang described above).
- **Self-test:** passes with blocks of 8 cities (`BLOCK=3`, all four parts), and so does the new `proto pathtest`.
