# Measure lower bounds for large instances

Type: prototype
Status: resolved
Blocked by: 03, 10
Map: ../map.md

## Question

How long does `inst.lower_bound()` take, and how good is the bound?

Ticket 10 makes it a public method. Ticket 03 only estimates the cost: seconds to tens of seconds for the final 1-tree on the complete graph at 100,000 cities, and impractical at 1 million without a spatial index.

- Measure time and bound at 5,000 to 100,000 cities given as coordinates, uniform and clustered, and for matrices up to 10,000 cities.
- How many rounds of ascent on the sparse graph are worth it? The solve uses up to 100 (ticket 13).
- Does the method need a time budget of its own, and what should it do at 1 million cities?
- Include asymmetric instances and endpoint modes. The bound must leave out the cost of a locked edge (ticket 05).
- Rounding needs a safety margin, as in ticket 08. Check that its margin, which grows with the square of the number of cities, is not too large here.

## Answer

Decided with the user on 2026-12-23: the proposal as it stood, explicitly without a time budget and with the warning for cities along a line in the docs.

**`lower_bound()` is cheap at every size the solver is meant for: about 0.4 s at 10,000 cities, 5 to 6 s at 100,000 and 70 s at 1 million, with a gap of 0.5 to 0.85% to the best known tour on all but one benchmark instance (xmc10150, 1.6%).** It is valid but useless for cities along a line: half the optimum, a gap of about 100%.

**What the spec should commit to**

1. **Method:** ascent with spanning trees on a sparse graph, then a check of all pairs, repeated until no pair is missing. Only the value after a check that found nothing counts as a bound. If the tree without prices gives a higher value, return that (not built and not tested, see the findings). No tour is needed.
2. **100 rounds, fixed** (asymmetric: 1,000), with one extra check halfway. Steps start at the mean edge of the first tree and shrink to 0.3% of it.
3. **Steps for whole clusters** beside those for single cities, limited to a degree of -1 to 1. Without them, clustered instances end 1.4 to 2.3 points worse.
4. **Coordinates:** the check uses the k-d tree. A spatial index is worth it from the smallest sizes on. The search per quadrant must skip boxes that only touch the city's own x or y.
5. **Matrices:** the check goes row by row. The sparse graph starts from the cheapest edges per row and also gets each city's cheapest edges to the groups Kruskal joined later. 2.5 to 3.6 s at 10,000 cities.
6. **Asymmetric:** on the original matrix, with 1,000 rounds, starting from the assignment's prices. Matrices that one price per city makes symmetric (ticket 14 detects them) start from those prices instead. About 2 to 5 s at 3,162 cities and up to 16 s at 10,000. (Ticket 20: on some matrices of 10,000 cities this assignment code alone took 42 s; its repair brings that to 6 s and belongs here too.)
7. **Endpoint modes:** leave the invented city between end and start out of the tree. No locked edge, no dummy city, no extra time.
8. **Margin:** ticket 16's, with its condition written into the spec: the check must compare the same computed keys that built the tree.
9. **No time budget and no option for the number of rounds** in version one. The result is the same on every run and every machine, the time is predictable, and Ctrl-C stops it (ticket 10). At 1 million cities nothing special happens; the docs give the time and memory.
10. **Docs:** "about 5 seconds per 100,000 cities given as coordinates. Even an optimal tour typically shows a gap of 0.5 to 0.9%, on some instances more. If the cities lie along a line or in a long, narrow strip, the bound can be as low as half the optimum, a gap of 100%."

**Target** (ticket 11 has none for this method), on this machine, one core:

- **Gate:** no bound above a known optimum, on any instance and in any endpoint mode. At most 1 s at 10,000 cities and 10 s at 100,000 given as coordinates. Gap at most 1% on the instances of the table "Time and gap for coordinates" except xmc10150 (2%).
- **Goal:** the published Held-Karp values to within 0.05% everywhere.

**What speaks against it**

- The bound cannot tell a good tour from a very good one: about 0.7% is left even for an optimal tour, while the solver's tours differ by hundredths. It answers "is this tour far off?", not "which of two tours is better?". Tighter bounds would need cutting planes, which are ruled out.
- Cities along a line get a useless bound (half the optimum), and long, narrow strips a weak one. A user who takes `gap` at face value would think a perfect tour is bad. More rounds help only up to about 100 cities.
- The asymmetric ascent is touchy: on code253, checking more often cost 17% of the bound. Ten real instances are few to rely on.
- The cluster steps are my own construction, not taken from a paper. They were tuned on 16 generated instances of 3,000 to 100,000 cities and then checked on 12 benchmark instances. A real map with clusters inside clusters was not tried. A bad choice of prices can only weaken the bound, never make it wrong.
- Roughly 200 to 250 lines (estimated from the prototype) beyond what `solve` needs anyway (k-d tree, sparse graph, ascent), most of it for the check and for matrices.
- 1,000 rounds for asymmetric instances against 100 for symmetric ones is one more rule. It rests on 18 instances, and at 10,000 cities on one made-up matrix.
- No time budget means that a user with 1 million cities waits over a minute without a way to shorten it. An argument can be added later without breaking anything; the prototype shows that it works.

## Findings

2026-12-23, prototype in [prototype-lower-bound](../prototype-lower-bound/). Raw results and scripts are in `bench/work/t18/` (ignored by Git). One pinned core, one run at a time under the shared lock, 1.5 GB limit. In 519 logged runs with a known optimum, tour or published Held-Karp value to compare with, no bound was above it.

**Method**

1. Sparse graph from the k-d tree: the 8 nearest cities plus 2 per quadrant, about 6 edges per city. Matrices: the 8 cheapest per row, asymmetric ones 8 out and 8 in, plus edges between groups (see the matrix section).
2. Ascent as in ticket 13: Kruskal on the sparse graph, prices moved by the degrees, steps shrinking by a fixed schedule. No tour is needed. The tree value of this step is not a valid bound.
3. Check of all pairs. Kruskal's joins put the cities in an order in which every part it ever joined is one stretch, so the dearest edge on the tree path between two cities is the largest value between their places. Pairs that would make the tree cheaper join the sparse graph, and the tree is rebuilt until no such pair is left.
4. The bound is the value of that tree plus its closing edges, minus the rounding margin.

**The check with the k-d tree.** Every pair of cities was joined by exactly one step of Kruskal. For each step, every city of the smaller part looks for an edge leaving its part that is cheaper than the joining edge. That is at most n log n searches, each cut short by that edge's key. A box of the tree is skipped if all its cities belong to the part, or if the distance to the box plus the lowest price in it is too dear. The bound of a box goes through the same rounded steps as an edge's key, and each step is monotone, so no pair is missed because of rounding.

**Clustered cities need steps for whole clusters**

- With ticket 13's steps, uniform cities are done after 100 rounds, but clustered ones are far from it: on C10k.0 the gap was 3.0% after 100 rounds, 2.6% after 1,000 and 2.2% after 3,000 (`log/rounds`). One city's step is a fraction of a mean edge, while a cluster has to move by a fraction of the distance to the next one.
- **Fix:** a cluster is priced like one big city. Every part that Kruskal joins on the way to the first tree counts as a cluster. Its degree is the sum of its cities' (degree - 2), its step is in proportion to how much dearer the edge that joins it to the rest is than its own dearest edge. Real clusters stand out by themselves, there is no threshold, and it costs about 25 lines and 20% more time per round.
- **The degree must be limited to -1 to 1.** Without a limit, large areas that are no clusters collect large sums: at 100,000 uniform cities the bound got 2.1% worse, although nothing showed at 10,000.
- Tuned on `bench/work/tune/` only, not on the benchmark instances (`log/tune1` to `tune5`). % below the best bound seen, 100 rounds:

| | C10000.12 | C30000.11 | V10000.12 | V30000.11 | E100000.11 |
|---|---|---|---|---|---|
| Ticket 13's steps | 2.57 | 1.43 | 1.08 | 0.93 | 0.01 |
| With cluster steps, weight 0.05 | 0.18 | 0.17 | 0.06 | 0.10 | 0.00 |
| weight 0.2 | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 |

- The weight hardly matters between 0.1 and 0.8 (four more instances). Chosen: 0.2, and steps that shrink to 0.3% instead of 1%.

**Rounding margin, reading ticket 16's argument again**

- It holds. A tree that is cheapest under the computed keys is also cheapest under every growing function of them, so an error in each key costs at most a few epsilons of the chosen keys and of the largest price per edge.
- **It rests on one condition: the tree must be the cheapest under the computed keys, for every pair.** So the check has to compare those very numbers. The k-d tree search does, because its box bounds round the same way (see above). A search that compared, say, squared distances would break it.
- The factor n + 1 pays for adding up n costs one after the other, not for the keys.
- Rounding in the reported cost of a tour is covered too: that sum is off by at most n x machine epsilon / 2 of the tour's cost. The margin is larger, unless the chosen costs and prices together are below 1/32 of the tour's cost, and then the bound is far below it anyway.
- **Costs are taken as computed.** For plain Euclidean distances the bound is about the rounded square roots that the solver adds up, not about real distances. The difference is about one part in 10^16 per edge.

**Time and gap for coordinates** (final settings: 100 rounds, one extra check halfway; `log/main`, one run each; the columns for 30 rounds and ticket 13's steps are from `log/bench`, without the extra check)

| Instance | Cities | Time | of it the check | Gap | Below the published Held-Karp value | Gap, 30 rounds | Gap, 300 rounds | Gap, ticket 13's steps | Memory |
|---|---|---|---|---|---|---|---|---|---|
| pcb3038 | 3,038 | 0.11 s | 0.01 s | 0.84% | 0.03% | 0.95% | 0.83% | 0.90% | 6 MB |
| fnl4461 | 4,461 | 0.15 s | 0.01 s | 0.58% | 0.03% | 0.70% | 0.56% | 0.62% | 6 MB |
| xmc10150 | 10,150 | 0.45 s | 0.06 s | 1.57% | - | 1.77% | 1.54% | 1.68% | 12 MB |
| E10k.0 | 10,000 | 0.40 s | 0.05 s | 0.73% | 0.03% | 0.87% | 0.72% | 0.77% | 11 MB |
| C10k.0 | 10,000 | 0.49 s | 0.07 s | 0.74% | 0.07% | 1.35% | 0.69% | 3.04% | 11 MB |
| d18512 | 18,512 | 0.73 s | 0.10 s | 0.51% | 0.03% | 0.76% | 0.50% | 0.57% | 18 MB |
| E31k.0 | 31,623 | 1.40 s | 0.20 s | 0.67% | 0.03% | 0.83% | 0.65% | 0.71% | 30 MB |
| C31k.0 | 31,623 | 1.71 s | 0.26 s | 0.70% | 0.06% | 1.25% | 0.66% | 2.30% | 32 MB |
| pla33810 | 33,810 | 1.74 s | 0.27 s | 0.65% | 0.13% | 0.90% | 0.60% | 0.87% | 31 MB |
| pla85900 | 85,900 | 4.60 s | 0.76 s | 0.51% | 0.11% | 0.74% | 0.47% | 0.75% | 82 MB |
| E100k.0 | 100,000 | 4.86 s | 0.68 s | 0.67% | 0.02% | 0.83% | 0.66% | 0.71% | 89 MB |
| C100k.0 | 100,000 | 5.95 s | 0.91 s | 0.73% | 0.05% | 1.26% | 0.70% | 2.12% | 96 MB |

- Gap to the optimum on TSPLIB instances, otherwise to the best known tour, which is itself up to a few hundredths above the optimum.
- The published values are the DIMACS list's Held-Karp bounds (`bench/work/dl/opts.html`). They are the best this method can reach, and it gets within 0.02 to 0.13% of them. What remains of the gap belongs to the method, not to the number of rounds.
- **100 rounds are enough:** three times as many gain 0.01 to 0.05 points. With 30 rounds the gap grows by up to 0.6 points on clustered cities.
- Clustered cities take about 20% longer than uniform ones and end with the same gap.

**The check of all pairs** (one run each, both variants give the same bound)

| Cities, uniform | k-d tree, 2 passes | Row by row, 2 passes |
|---|---|---|
| 10,000 | 0.04 s | 0.66 s |
| 31,623 | 0.13 s | 6.8 s |
| 100,000 | 0.45 s | about 70 s (extrapolated) |

- Row by row is quadratic. For coordinates it costs more than the ascent from about 15,000 cities on, so the k-d tree is worth it at every size this method is for.
- One pass finds 0 to 200 missing pairs, and one or two more passes finish. The first pass already happens halfway through the ascent: the prices then adapt to the pairs it found. Without that, up to 0.2% of the bound was lost on circuit-like instances (pla33810, V10000.12); with it less than 0.05%.

**Endpoint modes**

- **Neither a locked edge nor a dummy city is needed.** A path is a round trip through one invented city with two free edges. Leave out exactly that city from the tree: the bound is then the spanning tree of the real cities plus the prices of the two ends (fixed ends: their prices, free ends: the lowest ones). A locked edge never appears, so its cost cannot get in. This is about 10 lines, for all modes, symmetric and asymmetric.
- Against 29 path and round-trip optima proven in ticket 16 (50 to 100 cities): no bound is above the optimum, and the gaps (0 to 2.2% after 100 rounds) are about those of ticket 16's root.
- Time is the same or a little shorter than for a round trip: 0.31 to 0.33 s against 0.41 s at 10,000 cities, 4.1 s at 100,000 (uniform, both ends fixed), 5.2 s (clustered, both ends free).
- The bound falls as it should: C10k.0 has 32.76 million as a round trip, 32.73 with both ends fixed, 32.59 with a fixed start, 32.48 with both ends free.

**Size of the margin** (absolute, final settings; whole-number costs)

| Instance | Bound | Ticket 16's margin | Ticket 08's margin |
|---|---|---|---|
| E10k.0 | 71.3 million | 0.007 | 0.26 |
| C100k.0 | 103.9 million | 2.8 | 27 |
| pla85900 | 141.7 million | 2.8 | 18 |
| E1000000.11 | 708.6 million | 10 | 2,530 |

- Both are far too small to matter next to a gap of 0.7%: ticket 16's is at most 3 parts in 100 million, ticket 08's 4 parts in a million.
- **Checked against exact arithmetic:** for five runs with 10,000 to 33,810 cities, the value was computed again without rounding, with a different algorithm (Prim over all pairs, whole numbers of 128 bits; `log/audit10`). The two agree to within 0.0000005, about a millionth of the margin or less. That also confirms that the k-d tree missed no pair. The largest error in the self-test was 1.4% of the margin, on instances of up to 10 cities.
- Ticket 16's is still the better choice. It needs no largest cost, so one missing connection of 1e9 in a matrix does not blow it up.

**1 million cities** (`log/mil`, one run each)

| Instance | Rounds | Time | of it the ascent | the check | Memory | Bound |
|---|---|---|---|---|---|---|
| E300000.11 | 100 | 16 s | 13 s | 2.7 s | 241 MB | 388.28 million |
| E1000000.11 | 100 | 67 s | 52 s | 11 s | 803 MB | 708.55 million |
| E1000000.11 | 10 | 21 s | 6 s | 11 s | 803 MB | 689.14 million |
| C1000000.11 | 100 | 74 s | 57 s | 13 s | 866 MB | 328.86 million |

- It simply works, below the 1.5 GB limit, so no special rule is needed for this size. Ticket 03's worry was the check on the complete graph; with the k-d tree it is the smaller part.
- There is no good tour to compare with. The published Held-Karp value for another uniform instance of this size (E1M.0) is 708.70 million, 0.02% above this bound. A gap of about 0.7% to the optimum is therefore likely, but not measured.
- The time grows slightly faster than the number of cities: 49 microseconds per city at 100,000, 67 at 1 million.

**A time budget** (`log/sec`): the number of rounds has to be fixed before the ascent, because the steps shrink over all rounds. So the prototype runs one check first, times it and one round, and fits the rest.

| Instance | Budget | Took | Rounds | Gap | Gap with 100 rounds |
|---|---|---|---|---|---|
| E100k.0 | 2 s | 2.2 s | 24 | 1.03% | 0.67% |
| C100k.0 | 2 s | 2.5 s | 20 | 2.65% | 0.73% |
| C10k.0 | 0.2 s | 0.23 s | 26 | 1.70% | 0.74% |
| C10k.0 | 0.02 s | 0.09 s | 0 | 17.2% | 0.74% |

- It works, but a budget is overshot by 10 to 25%, because the last check takes longer than the first, and there is a minimum: building the sparse graph and one full check, about 1 s at 100,000 cities.
- The bound then depends on the speed of the machine. With a fixed number of rounds it is the same every time.

**Matrices of 10,000 cities** (`log/mat10b`; reading or building the matrix not counted; memory 0.8 GB, nearly all of it the matrix)

| Matrix from | Rounds | Time | Sparse graph | Assignment | Ascent | Checks | Bound |
|---|---|---|---|---|---|---|---|
| E10k.0 | 100 | 2.5 s | 1.0 s | - | 0.3 s | 1.1 s | gap 0.74% |
| C10k.0 | 100 | 3.6 s | 1.9 s | - | 0.6 s | 1.1 s | gap 0.75% |
| E10k.0, asymmetric | 100 | 4.9 s | 1.3 s | 1.2 s | 0.7 s | 1.7 s | 80.29 million |
| C10k.0, asymmetric | 100 | 6.4 s | 2.4 s | 1.2 s | 1.0 s | 1.7 s | 36.68 million |
| C10k.0, asymmetric | 1,000 | 16.0 s | 2.4 s | 1.2 s | 10.6 s | 1.7 s | 36.82 million |

- The row-by-row check takes about 0.35 s per pass (0.55 s asymmetric), so quadratic time is fine at this size.
- **The cheapest edges per row are not enough.** On clustered cities all 8 stay inside the cluster. The ascent then runs on a graph with single links between clusters: C10k.0 ended at a gap of 7.7% after 16 passes, and its asymmetric version below the assignment bound after 39 passes and 22 s of checking (`log/mat10`).
- **Fix, about 25 lines:** first make the unpriced tree correct. Seen from any city, Kruskal joined the others in groups. Take the cheapest edge to each group and keep the 5 that come relatively closest to replacing a tree edge. That costs 0.6 to 1.5 s at 10,000 cities, and matrix and coordinates then give the same bound (within 0.01% on C3000.11, C10000.11, E3000.11 and C10k.0).

**Asymmetric instances** (`log/asym3b`, `log/asymrealb`; % below the published Held-Karp value and total time)

Two starts were compared: prices from the assignment problem (ticket 14's code), or prices that make the two directions of the matrix as equal as possible.

| 3,162 cities, seed 30 | Assignment, 100 rounds | Assignment, 1,000 rounds | Equal directions, 100 rounds | Equal directions, 1,000 rounds |
|---|---|---|---|---|
| amat | 0.04% in 0.5 s | 0.02% in 1.9 s | 1.01% | 0.80% |
| coin | 0.41% in 0.6 s | 0.11% in 2.3 s | 0.39% | 0.13% |
| crane | 0.74% in 0.5 s | 0.14% in 1.9 s | 0.58% | 0.16% |
| disk | 0.10% in 0.8 s | 0.04% in 2.2 s | 2.76% | 0.24% |
| rtilt | 4.67% in 2.6 s | 2.59% in 4.5 s | 0.23% in 0.5 s | 0.17% in 2.0 s |
| shop | 0.01% in 3.6 s | 0.00% in 5.1 s | 0.08% | 0.03% |
| stilt | 1.57% in 0.8 s | 0.30% in 2.3 s | 2.11% | 0.24% |
| super | 0.06% in 0.7 s | 0.01% in 2.4 s | 0.06% | 0.03% |

- **1,000 rounds pay off here,** unlike for coordinates. On 10 real instances (`forftp`, 43 to 1,000 cities) the assignment start with 1,000 rounds was at most 0.30% short, in at most 0.9 s. With 100 rounds code253 was 6.8% short and p43 had almost no bound (2,938 instead of 5,611).
- **The assignment start is essential:** without it, even with 1,000 rounds, four of the 10 real instances got no useful bound and two more only 84 to 85% of the published value. The ascent exploits pairs that are missing in the sparse graph, see "When the last check takes the bound away".
- The exception is rtilt, a symmetric instance in disguise. Ticket 14 already detects those; they should take the other start.
- The assignment's own value is a valid bound too and is used if it is higher. It takes up to 3.2 s at 3,162 cities (shop).
- No bound was above a published Held-Karp value or optimum.

**Stress test: 50,000 cities in awkward places** (`log/odd`, `log/line`; 100 rounds, one run each)

| Cities | Time | Bound | Gap |
|---|---|---|---|
| on 900 places, about 55 each | 4.6 s | 89,900 | 0.1% (optimum 90,000) |
| on a circle | 2.0 s | 6,281,882 | 0.01% to the tour around it |
| in two small areas far apart | 2.5 s | 2,217,046 | no tour to compare with |
| on one straight line | 1.5 s | 1,003,036 | **99%** (optimum 1,999,752) |

- **No bound is above the optimum or tour, but on a line it is useless: half the optimum.** A tour runs along the line and back, a spanning tree only along it. To show the way back, the prices would have to form one slope over all cities, and small steps per city do not get there: the gap is 48% with 100 cities and 88% with 1,000. 1,000 rounds close it for 100 cities (0.1%), not for 1,000 (48%).
- **Long, narrow areas suffer too.** 10,000 cities in a strip of 1,000,000 x 100: a gap of 82% to a simple tour out and back. At a width of 1,000 it is 17%, probably in part because that simple tour is not the best one. The bound stays valid, but the docs should name the case: cities along one road, coast or pipeline.
- **A slow spot, found and fixed:** the search for the nearest cities per quadrant went through all cities that share the same x or y, which took 9.7 s on the line. It compared with `>` instead of `>=`. Now it takes 0.06 s. The self-test passes, and four instances run again (line, two areas, E10k.0, C10k.0) give the same bounds. The tables above were measured before this fix. `prototype-core-search/src/geo.rs` had it too, fixed in [ticket 21](21-clustered-prices.md).

**When the last check takes the bound away** (`log/line`, `log/parts`)

- The ascent only sees the sparse graph. If it runs long on a poor one, it raises prices that a missing pair would undercut. The last check then corrects the value, and little may be left: with 10,000 rounds, 10,000 cities on a line fell from 1.3 million to below 0, so the method returned 0. The result is valid, but worse than after 100 rounds.
- With the proposed settings this did not happen: in the final runs the last check took away at most 0.05% (code253; pla33810 0.04%). With the equal-directions start it did, on rbg443, td1000.20 and td316.10. On code253 the value was below 0 even before the last check.
- **More checks on the way are no cure.** With 10 parts instead of 2, that start got from 11% to 99.9% of the published value on td316.10, from 84% to 99.0% on dc563 and from 85% to 95% on dc895, and 20 parts rescued the line (1.33 million). But rbg443 and code253 still got nothing, and td1000.20 only 29%. With the proposed assignment start, code253 even fell from 99.7% to 82.5%.
- So the spec needs a **fallback**: also compute the value of the tree without prices after a full check, and return the higher one. For asymmetric matrices the assignment's value already plays that part. Not built here.

## Assumptions

Decided without asking, as instructed:

- All percentages of a gap, also "below" and "short", are relative to the lower bound, as in the glossary. "Of the published value" is relative to that value.
- The gap is measured against the optimum where it is known (TSPLIB), otherwise against the best tour in `bench/bench.py`. The best tours of the DIMACS instances are not proven optimal, so their gaps are slightly too large.
- Asymmetric instances with a known published Held-Karp value are compared with that value: it is what this method can reach at best.
- For matrices of 10,000 cities the prototype builds the matrix from E10k.0 and C10k.0. The asymmetric one makes each direction dearer by its own random share of up to 30%. No file of that size was at hand, and generating one takes a text file of about 800 MB.
- The optimum of pla33810 (66,048,945) and the published Held-Karp values come from the DIMACS page saved for ticket 01 (`bench/work/dl/opts.html`). xmc10150 is not on it.
- The settings were chosen on `bench/work/tune/` and on DIMACS seed 22. The benchmark instances were measured with earlier settings too, but not used to choose.
- Paths with only the end fixed also work. Ticket 10 rejects them, so they were not measured.

## Not covered

- One run per setting. The bound is the same every time; the time varies by some percent.
- No real road matrix: none is available.
- One core only.
- Path bounds above 100 cities have no known optimum to compare with. Nor has the asymmetric matrix of 10,000 cities.
