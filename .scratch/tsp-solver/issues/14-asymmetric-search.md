# Find a better heuristic search for asymmetric instances

Type: prototype
Status: resolved
Blocked by: 07
Map: ../map.md

## Question

Which search should the spec use for heuristic solves of asymmetric instances?

The search from ticket 07, run on converted instances for 10 s, is 28% above the best known tour on rtilt1000.20, 14% on shop1000.20 and 3% on disk1000.20. LKH is within 1% wherever it returns a tour. A fourth edge per move added nothing over three there.

- Why does it fail on these three, and not on ftv170, rbg443 and super1000.20? Candidates, starting tour and move set are the suspects.
- Is conversion still the right route, or should the search work on the original matrix with moves that never reverse a stretch? The map currently says conversion; a different result changes that note and ticket 09.
- Do candidates ranked by an assignment or 1-tree bound help? (Ticket 03 covers bounds without conversion.)

Tune on generated instances, and keep the 1.5 GB memory cap. Plain symmetric solves must not get slower.

From ticket 13: prices from spanning trees helped symmetric coordinate instances and are now part of the design. They are untested on matrices and asymmetric instances, so try them here.

From ticket 09:

- On five of six symmetric matrices, 0.3 s of direct search beat 10 s on the converted instance. Kicks per second are about the same, so the loss is in what each kick achieves (moves, candidates or temperature), not in speed.
- On C3000.12 the converted instance did better than the direct one; not explained.
- The starting temperature is scaled by the mean edge, which locked edges at cost 0 cut in half on converted instances. Doubling it helped a little.
- `prototype-core-search/conversion.py` runs this comparison.

From ticket 11: its speed targets cover round trips given as coordinates only. Set the target for asymmetric instances here.

## Answer

**Changed by [ticket 25](25-asymmetric-pick.md):** above the 7% mark both searches are tried, and the reference "prototype" for the speed target is the version with `--mode mix`.

Decided with the user on 2026-12-23: the proposal as it stood, including the rule that picks the search. Running both searches for the first tenth of the budget was offered as an alternative and not chosen.

**Drop conversion. Heuristic solves of asymmetric instances work on the original matrix, with two searches and a rule that picks one per instance:**

1. **Hidden symmetry:** if one price per city makes the matrix symmetric, use the symmetric search on it. Costs like "distance plus a service time at each city" are of this kind.
2. **Prices:** the assignment problem, then 1-tree ascent, with separate prices for leaving and entering a city, checked against runaway. Candidates are the 8 cheapest arcs out of and into each city by cost with prices.
3. **Assignment bound more than 7% below the 1-tree bound:** the symmetric search with reversals, on the average of both directions, with the exact cost of a reversal from running sums, without prices.
4. **Otherwise:** a search that never reverses. Moves of 3 and 5 edges, kicks that swap two neighbouring short stretches.

The array, the kick-and-undo loop, acceptance and the time budget are shared with the symmetric search; the differences are resolved at compile time.

**Speed target** for asymmetric round trips, on the six test instances, one core, median excess over five seeds. Gate: at most 0.10% at 10 s and 0.35% at 1 s on every instance, and no worse than the prototype by ticket 11's rule. For these instances "the prototype" is commit `9486fc7` (solver `proto-auto`), not `d1d3fbe` from ticket 11, which still has the old search. (Since ticket 25 it is commit `dc9f9aa`, with `--mode mix`.) Goal: 0.00% at 10 s on all six. All six optima are known, so no rival is needed; LKH would not do as a yardstick, since it returns no tour on shop1000.20. ([Ticket 27](27-asymmetric-gate.md) adds two instances and the path modes.)

**What speaks against it**

- **Two searches and a rule instead of one.** Conversion with the same prices and five edges would be simpler and is close on most families. It loses clearly where costs are nearly symmetric, which is what I would expect of road networks (no road matrix was measured).
- More code: about 250 lines for prices, candidates and start, and about 80 in the search.
- **The rule is the weakest part.** It was wrong on code253 (1.38% instead of 0.00%), and a wrong pick can be far worse (disk1000.20: 90% instead of 0.03%). On 12 to 14 cities it misses the optimum in 5 to 13% of the cases (ticket 17). A safer alternative is to run both for the first tenth of the budget and keep the better one; not tried. (Ticket 20: the rule misses the optimum in 28% of the runs at 15 to 60 cities, trying both in 3%. Ticket 25 therefore changed it.)
- The assignment and the ascent need several passes over the whole matrix. The time at 10,000 cities is only an extrapolation. (Measured in ticket 20: 1.8 to 8.2 s of setup with a repaired assignment.)

## Assumptions

- The time limit was cut from 3 to 1.5 hours while the work was running. Tuning runs are 1 s and one seed unless stated.
- "Asymmetric" means a full matrix here. Coordinates never give asymmetric costs in version one.
- Optima come from the DIMACS testbed's own lists. For coin, crane and stilt there are none, so excess is against the best tour seen in any run (1.0 to 2.4% above the published lower bound).
- LKH was not rerun; its rows are from ticket 06.

## Findings (2026-12-23)

Code: [prototype-core-search](../prototype-core-search/): `asym.rs` (new, about 250 lines), `atsp()` in `main.rs`, and branches in `search.rs` that are resolved at compile time. Runner: `asym.py`. Tuning instances and scripts: `bench/work/t14/` (Git-ignored), made by `gen.sh`: nine families, 1,000 cities, mostly seed 21. Seed 20, which the benchmark uses, was not used for tuning.

### Why the converted search fails: costs with a large share per city

**Main cause: in all three instances, much of an arc's cost depends on only one of its two cities.** Such a share is the same for every tour, but it misleads the search in two places. City prices remove it, and alone they fix most of the loss (search without reversals, 3 edges, 1 s, seed 21):

| | rtilt | disk | shop |
|---|---|---|---|
| Without prices | 67.35 | 6.18 | 20.04 |
| With prices | 0.69 | 0.51 | 0.04 |

- **Candidates:** the 8 cheapest arcs often lead to the same few cities, those that are cheap for everybody. On shop1000.20, 899 of 1,000 cities are in nobody's row, on rtilt1000.20 107, on disk1000.20 62.
- **The search itself:** with priced candidates but raw costs in the search, the loss stays large (rtilt 8.06, disk 4.01, shop 0.76, against 1.00, 0.08 and 0.02 with prices in both, 5 edges). The likely reason is that the shares distort the partial gains that decide which moves are tried; not tested directly.

**Second-order causes:**

- **Reversals (rtilt).** rtilt is a symmetric instance in disguise: subtract one price per city from the differences between the two directions, and exactly nothing is left. A search that can reverse stretches gets from about 1% to 0.13%.
- **The move set.** Without reversals there is 1 way to exchange 3 edges in sequence, 0 for 4, 8 for 5, 0 for 6 and 180 for 7 (counted by enumeration). This explains why a fourth edge added nothing. Five edges help once there are prices, but not before: without prices they made all three instances worse.

**The healthy ones:** super1000.20 has no left-out cities, and ftv170 has none and is small. rbg443 does have left-out cities (179), but 83% of its rows end in a tie, so an equally cheap candidate is usually there; not tested. The number of left-out cities alone does not predict failure: tmat1000.21 has 66 and converts well (0.88), disk1000.21 has 70 and does not (5.78).

### What each fix brings

These runs are from before the repairs listed under the held-out check, and use 10 walk steps where ticket 07 used 15. Excess in % after 1 s on 1,000 cities, seed 21, one run each. The last row is without prices on rtilt, stilt and coin and with 1-tree prices on the others:

| Search | rtilt | stilt | coin | crane | disk | shop | super | amat | tmat |
|---|---|---|---|---|---|---|---|---|---|
| Converted, as in ticket 07 | 50.82 | 1.78 | 0.21 | 0.44 | 5.78 | 17.68 | 0.88 | 32.40 | 0.88 |
| + prices | broken | 0.44 | 0.10 | 0.00 | 0.22 | 0.11 | 0.25 | 24.20 | 0.24 |
| 5 edges, no prices | 85.26 | 7.22 | 0.37 | 0.53 | 11.14 | 25.91 | 0.65 | 12.37 | 1.72 |
| + prices and 5 edges | 1.41 | 0.81 | 0.51 | 0.39 | 0.14 | 0.03 | 0.09 | 5.40 | 0.20 |
| Original matrix, no reversals, same settings | 1.00 | 0.24 | 0.18 | 0.07 | 0.08 | 0.02 | 0.07 | 4.41 | 0.16 |
| The same, prices from the assignment only | 1.31 | 1.27 | 0.96 | 0.33 | 0.24 | 0.07 | 0.54 | 4.76 | 0.17 |
| Original matrix, reversals allowed | 0.13 | 0.45 | 0.16 | 3.22 | 119.58 | 3.41 | 13.90 | 1050 | 34.04 |

- **Conversion itself is not the main loss, missing prices are.** With prices and five edges it comes close to the search on the original matrix. That one is a little better on all nine (one seed, partly within noise) at about the same number of kicks per second.
- **Reversals are the main reason to leave conversion.** They need the original matrix, and on nearly symmetric instances they win. Over 2 seeds at 3 s: 0.06 / 0.08 on stilt and 0.04 / 0.23 on coin, against 0.42 / 0.47 and 0.32 / 0.47 without.
- "Broken": prices were only fixed up to a constant that can move from all out-prices to all in-prices. That makes the forbidden edges of a converted instance look cheap. Centring the prices repairs it (the row with 5 edges has the repair).
- **Temperature** made no clear difference between 0 and 0.1. Its scale must ignore per-city shares, and the mean edge does not: on shop1000.20 it is about 1,270, while the whole tour is less than 2 per edge above the assignment bound. The prototype uses how much dearer the fifth candidate is than the first, without the top tenth.

### The two searches

**Without reversals.** The array and the kick-and-undo loop as for symmetric instances. Each city has two candidate rows, for arcs out and in, by costs with prices. Moves exchange 3 or 5 edges (tried 5, 5, 3, 3 candidates deep). Kicks swap two neighbouring stretches, together at most 50 cities; that gives 3 to 13 times the kicks per second of the random-walk kick, and helped most on amat (4.41 to between 1.5 and 3.2, depending on settings). Allowing 7 edges brought amat to 0.4 to 1.0 and changed little elsewhere, at half the kicks; a tuning detail for later.

**With reversals.** The symmetric search with its usual settings, on the average of both directions. A move's true cost also needs half the difference between the directions, summed along the tour; running sums over the array give that for a whole reversed stretch in constant time. The prototype shifts all later sums after every move, which costs time proportional to the number of cities; sums per block would avoid that and matter for large matrices. If no difference is left after prices, as on rtilt, the plain symmetric search runs unchanged.

**Choosing between them:** the assignment bound against the 1-tree bound. Assignments of nearly symmetric instances fall apart into pairs of cities, so the gap is large: published bounds give 13 to 18% on rtilt, stilt and coin, 4 to 6% on crane, at most 1.6% on disk, shop, super, amat and tmat. The prototype switches at 7% of its own, weaker 1-tree value. How asymmetric the costs look does not work as a rule: shop and super differ by only 8% between directions, and reversals fail there.

### City prices

- Assignment first, then the 1-tree ascent from ticket 13, with a price for leaving and one for entering each city. Better than the assignment alone on all nine families (one seed), but not on the real instances below (mean 0.73 against 0.62, mostly atex8). 1-trees alone fail badly (rtilt 46%, shop 14%).
- 300 rounds instead of 100 were chosen on four runs with hardly any difference (0.028 against 0.034).
- Using prices only to pick candidates, not in the search, is much worse (disk 4.01, shop 0.76).
- Ranking candidates by alpha or by cost with prices makes no clear difference (mean 0.68 against 0.71). Alpha is therefore not needed, although the benchmark still used it for 5 of the 8 candidates.
- **Without reversals, symmetric matrices are out of reach:** 1.65 on E1000.11 and 6.37 on C3000.11 after 1 s, against 0.14 and 0.00 with them. This is ticket 09's loss, and it stays even with prices and five edges.
- **Symmetric matrices, and the search with reversals: no gain.** C3000.11 got far worse (0.00 to 4.10 at 1 s, not explained), E1000.11 went from 0.14 to 0.00. All four stilt and coin instances got worse at 3 s (0.10 against 0.22 on average), though those runs also started cooler. So no prices there for now.

### Held-out check on real instances

Ten instances from the DIMACS real-world set, never used for tuning settings, 1 s, one seed. The first try was poor (code253 179%, big702 11%) and led to three repairs, so they are no longer fully untouched:

- **The ascent works on few arcs per city and can run away.** On code253 the tree value rose from 87,593 to 78 billion. Prices now count only if the tree is still better after adding the arcs that became cheap.
- **Ties must be broken at random.** Taking the lowest city numbers sends all cities to the same few candidates.
- **The assignment took up to 0.96 s** (dc895). With better first arcs and a greedy first matching it takes 0.08 s.

With the final version, `--mode auto`: 0.00 on kro124p, rbg403 and td1000.20, 0.01 to 0.18 on dc563, dc849, dc895, dc932 and big702, but **1.38 on code253 and 3.74 on atex8**. On both, the rule picks the search with reversals. On code253 that is the wrong pick: the search without them reached 0.00. On atex8 (600 cities) neither is good: 3.7 to 4.1 with reversals, 1.8 and 6.8 without. Not explained.

### Benchmark

Test instances, excess in %, median (all runs). `proto-auto` in [results.md](../bench/results.md), measured like the rivals. The other columns are from the day before.

| Instance | New, 1 s | New, 10 s | Only without reversals, 10 s | Only with reversals, 10 s | Converted (ticket 07), 10 s | LKH, 10 s | OR-Tools, 10 s |
|---|---|---|---|---|---|---|---|
| ftv170 | 0.00 (0.00, 0.00, 0.33) | 0.00 (0.00, 0.00, 0.00) | - | - | 0.33 | 0.00 | 13.36 |
| rbg443 | 0.00 (0.00, 0.00, 0.00) | 0.00 (0.00, 0.00, 0.00) | - | - | 0.00 | 0.00 | 1.32 |
| rtilt1000.20 | 0.25 (0.19, 0.25, 0.29) | 0.03 (0.02, 0.03, 0.04) | 0.85 | 0.03 | 28.36 | 0.95 | 12.27 |
| disk1000.20 | 0.08 (0.03, 0.08, 0.08) | 0.03 (0.03, 0.03, 0.03) | 0.03 | 90.10 | 3.16 | 0.01 | 113.67 |
| shop1000.20 | 0.01 (0.01, 0.01, 0.01) | 0.01 (0.00, 0.01, 0.01) | 0.00 | 2.33 | 14.08 | no tour | 12.67 |
| super1000.20 | 0.00 (0.00, 0.00, 0.00) | 0.00 (0.00, 0.00, 0.00) | - | - | 0.40 | 0.00 | 9.80 |

- `proto-auto` picked the search with reversals on rtilt1000.20 and the one without on the other five.
- It is ahead of LKH on rtilt1000.20, solves shop1000.20 where LKH returns no tour, trails by 0.02 on disk1000.20 and is level on the rest.
- The third and fourth column show what a wrong pick costs (one run each).
- The first 32 runs used a build without link-time optimisation and with the same settings, the last 12 the release build after a tidy-up of the price code.

### Larger matrices

3,162 cities, 5 s including reading the file, one run each, seed 30. There are no known optima, so this is the distance to the published lower bound; even an optimal tour would show some of it.

| Family | % above the lower bound | Assignment, s | 1-tree ascent, s |
|---|---|---|---|
| rtilt | 0.78 | not needed | not needed |
| stilt | 3.26 | 0.29 | 0.41 |
| coin | 1.87 | 0.11 | 0.45 |
| crane | 1.25 | 0.13 | 0.45 |
| disk | 0.09 | 0.46 | 0.46 |
| shop | 0.01 | 2.91 | 0.42 |
| super | 0.10 | 0.18 | 0.45 |
| amat | 7.46 | 0.12 | 0.38 |

- Prices usually take 0.5 to 0.9 s, but **the assignment takes 2.9 s on shop**. At 10,000 cities the whole-matrix passes alone cost about ten times as much, so expect several seconds, and far more on instances like shop. Not measured.
- The assignment bounds equal the published ones on all seven families where one was computed.
- On amat the greedy start is more than four times too expensive and the search does not recover in 5 s. Building the start from the assignment's own circles is the obvious next thing to try there.
- The prototype found the hidden symmetry of rtilt, picked reversals on stilt and coin (gap 13%), and none on crane (4%), disk, shop, super and amat, as intended.

### Symmetric solves are not slower

The old binary (`proto-baseline`) and the new one follow the same path to the same tour in three cases. Fastest of three runs: +2.5% on E10000.11 with prices, +0.7% on C10000.11 with prices and route kicks, -3.7% on E3000.11 as a matrix. The old binary alone varies by about 8% between runs, so no difference is measurable. The compiled code was not compared, unlike in ticket 09.

**Self-test:** passes with blocks of 8 and of 4 cities (`BLOCK=3`, `BLOCK=2`; `--parts 4 --part 0` to `3` splits it, about 1.5 minutes per block size). With the default block size it stops at "undo record too small", and so did the old binary. New in it: every search and price variant on 60 small random matrices, each move checked against a full rescore, and up to 11 cities also against dynamic programming. The optimum was reached in all but 0 to 2 of 45 cases per variant.

### Not measured, and caveats

- Cut for time: repeats during tuning, a second tuning seed for most settings, 10,000 cities, a fresh LKH run, swap kicks on converted instances, and one search that mixes both kinds of move.
- Route kicks were built in and pass the self-test in both searches, but their effect on quality was not measured.
- The rule that picks the search was set after seeing the gaps of the tuning families, and it picks wrongly on code253, one of ten real instances. Between 6% (crane) and 13% (coin) no instance tests it.
- Memory: the prototype copies the matrix to check for hidden symmetry, which breaks the 1.5 GB cap at 10,000 cities. This is not needed: both searches can rewrite one copy in place.
- With locked edges, greedy edge matching could pick a forbidden edge as an end's second choice. Fixed in `geo.rs` (`greedy`), it concerns instances with locks only.
- Fixed and free ends are covered by ticket 17: lock checks in the search with reversals, a changed matrix in the one without.
