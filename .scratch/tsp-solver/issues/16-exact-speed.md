# Make exact solve fast and see what sizes it proves

Type: prototype
Status: resolved
Blocked by: 08
Map: ../map.md

## Question

Which branching rule and which extras should the spec commit to, and which sizes are proven within practical time budgets, for symmetric and asymmetric instances?

Postponed from ticket 08 by the user on 2026-12-23. Start from `prototype-exact-solve/`, and keep its self-test passing.

- Compare branching rules: EnforceSparse, EnforceMaxRC and Shutler's rule (ticket 03).
- Measure what these add: excluding and requiring edges against the incumbent, a start from our heuristic solve, the assignment bound at the root for asymmetric instances.
- Report the share of instances proven within 10 s and 60 s. The asymmetric instances and their optima are in `bench/work/real/forftp` (second number in `optvals`). Small symmetric TSPLIB instances such as kroA100 still have to be downloaded.
- Include a real road matrix. None is available locally yet.
- Try a smaller rounding margin, scaled by the chosen edges instead of the largest cost in the matrix. It matters for fractional costs with missing connections (ticket 08).
- Try locked edges and a dummy city, for the endpoint modes.

Huge instances are postponed (user).

From ticket 11: it sets no target for exact solve. Set one here, from the sizes proven.

From ticket 10: `solve` runs the exact solve internally for up to 11 cities and is expected to return at once, in all endpoint modes, symmetric and asymmetric. Check correctness and worst-case time for that. `solve_exact` also accepts coordinates of any size, so decide what happens where a full matrix would not fit in memory.

## Answer

Decided with the user on 2026-12-23: the proposal, with two points settled explicitly: dynamic programming up to 14 cities instead of 11 (point 8), and stopping early on instances too large to branch on, even without a time budget (point 9).

**Measured again in ticket 20:** all asymmetric results here start from the search as it was before ticket 14. With the new one more is proven, so ticket 20 replaced the docs wording (point 10) and the asymmetric gate, and carries prices over from the last part handled.

**Exact solve is worth shipping, with trial branching, and for symmetric instances it is stronger than ticket 03 expected.**

**What the spec should commit to**

1. **One branch and bound on a short list of edges,** for symmetric and asymmetric instances, depth first, the side with the edge required first.
2. **Branching:** trial branching (5 edges picked by Shutler's rule, 10 ascent steps on both sides). If less code matters more, plain Shutler or the ticket 08 rule (city with the most edges); EnforceSparse and EnforceMaxRC are clearly worse here.
3. **Excluding and requiring edges against the incumbent, in every part.** Excluding is the most important extra by far.
4. **Start:** the incumbent comes from the heuristic solve, about n/500 s, counted in the time budget. When a better tour halves the gap, start over from the root.
5. **Asymmetric:** start the ascent from the assignment's prices. No separate assignment-based search.
6. **Margin:** scaled by the chosen edges, as derived in the findings.
7. **Endpoint modes:** a locked edge with cost 0 and a dummy city, with nothing else special.
8. **Up to 14 cities, `solve` uses dynamic programming, not this exact solve.** The proposal said 11; 14 also covers the sizes where ticket 14's rule sometimes misses the optimum (ticket 17). Measured with this prototype's test code, 280 instances per size and mode, one core: at most 0.8 ms at 11 cities, 6.7 ms at 14 and 19 ms at 15, always slowest with both ends free. For paths that code returns only the cost, not the order. The exact solve took up to 65 ms at 11 cities on instances with many ties. This changes tickets 03 and 10. The two then test each other.
9. **Coordinates never become a matrix.** The root starts with ticket 18's 100 rounds, keeps only the edges a better tour could use, and checks all pairs with ticket 18's k-d tree, row by row only for matrices. It needs memory for a few numbers per city. (Changed with ticket 18; the prototype here went row by row, and the combination was not tested.) If too many edges remain, `solve_exact` stops after the root and returns the incumbent, the lower bound and `proven_optimal=False`, even without a time budget.
   - The limit must cover edges times search depth, because every open part holds its own list: about 3.3 MB each at 1,000 cities, so some 450 open parts fill 1.5 GB. Storing only the changes would avoid that, but was not built.
   - The root must reserve time for one check of all pairs. Until then the only valid lower bound is 0, or the assignment bound on asymmetric instances.
   - In practice, branching pays off up to a few hundred cities; above about 1,000 the result is a gap, not a proof.
10. **Docs** (wording from ticket 20): "usually proven within 10 s: symmetric up to about 150 cities, asymmetric up to about 80, often up to 100. No promise." Name the exceptions openly: pr76 (76 cities) and p43 (43 cities) stay open.

**Target for exact solve** (ticket 11 left it to this ticket), on this machine, one core, 10 s including the start, on the instances listed under Findings:

- **Gate:** no wrong proof and no lower bound above a known optimum, on any instance. Symmetric: at least 51 of the 55 instances up to 107 cities proven (now 54) and 14 of the 19 with 108 to 160 (now 16). Asymmetric (changed by ticket 20): at least 10 of the 13 up to 60 cities (now 11), 20 of the 26 with 61 to 107 (now 22) and 4 of the 6 with 253 to 443 (now 5).
- **Goal:** pr76, kroB150 and kroA200 within 60 s, and asymmetric instances of 100 to 200 cities such as ftv170.

**What speaks against it**

- Trial branching beat plain Shutler by one instance of 16 and about 10% in mean time, on single runs and few instances. It was slower on the random matrix (0.86 s against 0.46 s). It is about 40 more lines.
- All settings were tuned with limits of 3 to 5 s on 16 to 20 instances. Longer runs may prefer others.
- Carrying prices over from the last part handled looks better than starting from the parent's (1.02 s against 1.14 s on 11 instances), but the final series ran without it. Ticket 20 confirmed it on more instances and adopted it.
- EnforceSparse losing contradicts Fages & Lorca (ticket 03), who found it best. This is our own version of the rule, on 20 instances with a 4 s limit.
- All 143 instances have whole-number costs, while the default metric is plain Euclidean. The uniform and clustered ones are the better guide: their costs are in the millions, so rounding the bound up hardly helps.
- Asymmetric proofs depend on a good start tour, which ticket 14 has to deliver.
- Stopping after the root contradicts "no limit without a time budget" (ticket 10), so the docs must say it.
- Depth-first search hardly raises the lower bound before it finishes: an unproven result reports about the root bound. Working on the part with the lowest bound first would report a better gap, but needs more memory. Not tried.

## Findings

2026-12-23, prototype in [prototype-exact-solve](../prototype-exact-solve/): `src/search.rs` (new), `src/main.rs`, and the driver `run16.py`. Raw results and scripts are in `bench/work/t16/` (ignored by Git). One pinned core, runs one at a time under the shared lock.

**Data**

- 40 small symmetric instances from the official TSPLIB site at Heidelberg University (`https://comopt.ifi.uni-heidelberg.de/software/TSPLIB95/tsp/`; plain HTTP timed out), downloaded 2026-12-23 with the user's permission. They are in `bench/work/t16/tsplib/`, never committed, with checksums in `bench/work/t16/TSPLIB.sha256`. Optima come from `TSP-BEST.html` on the same site.
- No real road matrix: still a gap.

**A margin from the chosen edges only**

- Let each edge's key be its cost plus the two prices, as computed, and let the tree be the cheapest under these rounded keys. Each true key is at least f(key) = key - r (|key| + 4P), where P is the largest price and r is a few machine epsilons.
- f grows with the key, and a tree that is cheapest under some keys is also cheapest under every growing function of them. So no tree can truly cost less than f summed over the chosen edges. Costs of edges that were not chosen, such as 1e9 for a missing connection, drop out.
- The same holds with required edges, and on symmetric instances for the two edges of the city left out of the tree.
- On asymmetric instances those two must be one leaving and one entering, to different cities, so "cheapest under every growing function" does not apply. But costs are never negative, so |key| is at most key + 4P, and each true key is at least (1 - r) key - 8rP. That is linear in the key, so the same pair stays cheapest. The factor n + 1 on the sum of prices below covers the terms with P.
- The key of an edge must come out the same from both ends, so the two prices are added first.
- Used here: 16 (n + 1) x machine epsilon x (chosen costs + sum over cities of |price| x (edges at the city + 2)). It needs no incumbent and no matrix, so ticket 18 can use it as it is.

**Root bound** (15 asymmetric and 4 symmetric instances)

- The published Held-Karp values (`forftp/hkbounds`) are reached to within 0.1% on every instance compared, but only if the ascent is patient: halve the step after 100 iterations without progress, and stop when it has fallen to a thousandth. Halving after 5, as for the parts further down, gave 1876 instead of 1909 on ftv70 and 584 instead of 5611 on p43.
- A long ascent is cheap, because it runs on a few candidates per city. In the final series the root took at most 0.25 s up to 200 cities where the start tour was not improved, with exceptions: dc112 needed 1.6 s in a separate test, and the instances with 253 to 443 cities 3.5 to 3.8 s.
- **Assignment bound:** starting the ascent from the assignment's prices makes the first bound at least the assignment bound, so it needs no search of its own. With a patient ascent it changes the root bound by less than 0.1% on 13 of 15 instances. On rbg323 and rbg443 it is essential: with it the bound is the optimum (1326, 2720), without it there was no valid bound after 10 s.
- With fewer iterations the assignment start was worse than starting from 0 on ft53, ftv70, dc112 and rtilt100.0.

**Branching rules** (20 instances of 48 to 323 cities, 4 s limit, one run each, heuristic start of 0.1 s not counted; unproven counts as 8 s)

| Rule | Proven | Mean | kroA100 | kroB100 | E75.1 | ftv70 | kro124p |
|---|---|---|---|---|---|---|---|
| EnforceSparse | 12 | 3.58 s | > 4 s | > 4 s | > 4 s | 2.29 s | 1.35 s |
| EnforceMaxRC | 9 | 4.63 s | > 4 s | > 4 s | > 4 s | > 4 s | 1.51 s |
| Shutler | 15 | 2.35 s | 0.74 s | 0.27 s | 0.49 s | 3.29 s | 0.25 s |
| City with the most edges (ticket 08) | 15 | 2.47 s | 0.61 s | 0.59 s | 1.44 s | 3.43 s | 0.39 s |

Then a fifth rule, **trial branching**: take the 5 edges Shutler's rule likes best, try both sides of each with 10 ascent steps, and branch on the edge with the largest product of the two bound increases. A side that turns out impossible is settled at once. 16 instances, 3 s limit, unproven counts as 6 s:

| Setup | Proven | Mean | kroA100 | E75.1 | ftv70 | Parts for kroA100 |
|---|---|---|---|---|---|---|
| Shutler | 10 | 2.47 s | 0.74 s | 0.48 s | > 3 s | 3,487 |
| Trial, 5 edges, 10 steps | 11 | 2.21 s | 0.40 s | 0.35 s | 1.74 s | 483 |
| Trial, 8 edges | 11 | 2.23 s | 0.40 s | 0.33 s | 1.72 s | 391 |

Fewer ascent steps per part (15 instead of 30) made no clear difference. pr76, rtilt100.0, coin100.0, p43 and rbg323 stayed unproven under every setup.

**Up to 11 cities, as `solve` would run it** (`proto-exact tiny 300`: nearest city, then exact solve, one pinned core; half the instances have 11 cities, the rest 1 to 11)

- 16,800 solves over 14 kinds of instance (uniform, duplicates, clusters, random matrices, many ties, all costs equal, missing connections at 1e9; whole and fractional; symmetric and asymmetric) and all four endpoint modes agree with dynamic programming on the original matrix, without locked edge or dummy city.
- Mostly under 1 ms, but with bad cases:

| Mode | Slowest exact solve | Slowest dynamic programming, 11 cities (second run, 1,400 solves) |
|---|---|---|
| Round trip | 22 ms (50 ms in the second run) | 0.6 ms |
| Both ends free | 65 ms | 0.7 ms |
| Fixed start, free end | 39 ms | 0.5 ms |
| Fixed start and end | 5 ms | 0.5 ms |

- The slow cases are fractional costs with many ties (11 cities on a 3 by 3 grid) and clusters 10,000 apart with cities 1 apart. The second kind averages 19 ms with both ends free.
- Dynamic programming needs about 0.2 to 0.5 ms at 11 cities whatever the costs are, and 11 times 2^11 numbers of memory.

**Endpoint modes at normal sizes** (nearest-city start, 4 s limit)

- E50.3, E75.3, E100.3, C75.3, M100.3, ftv47 and ry48p were proven in all four modes, in 0.006 to 2.3 s. Paths were neither consistently harder nor easier than round trips. kro124p was proven in one of its four modes; its round trip needs the heuristic start (0.2 s with it, not proven in 4 s without).
- Locked edge: required from the start, with its cost set to 0 in the working copy, so that it stays out of cost, bound, gap and tolerance.
- Dummy city: an ordinary city with cost 0 to all others, joined to every city in the first list of candidates. Any leaf of the tree can be the city left out, and the best one is taken each time, so the dummy needs no special role.

**Sizes proven** (final setup, 143 instances in random order, one run each, one pinned core, 1.5 GB limit; times include the heuristic start of n/500 s, at least 0.1 s)

| Cities | Symmetric: within 1 s | within 10 s | Asymmetric: within 1 s | within 10 s |
|---|---|---|---|---|
| up to 60 | 21 of 21 | 21 of 21 | 11 of 13 | 11 of 13 |
| 61 to 107 | 31 of 34 | 33 of 34 | 12 of 26 | 17 of 26 |
| 108 to 160 | 13 of 19 | 16 of 19 | 0 of 8 | 0 of 8 |
| 161 to 200 | 0 of 11 | 4 of 11 | 0 of 5 | 0 of 5 |
| 253 to 443 | not tried | | 0 of 6 | 0 of 6 |

- Symmetric: 40 TSPLIB instances and 45 generated ones (uniform, clustered, random matrix; 50 to 200 cities; seeds 3 to 6). Asymmetric: `forftp` up to 443 cities, and two generated instances of 100 cities from each of 9 DIMACS classes (seeds 1 and 2).
- **Open after 10 s, symmetric:** pr76, pr136, kroB150, E150.4, and from 175 cities kroA200, kroB200, rat195, d198, si175, E200.4, C200.4. Gaps 0.15 to 1.5%, pr76 2.8%.
- **Open after 10 s, asymmetric:** p43, atex4, atex5; rtilt, stilt and coin (both of each), one crane and one disk; everything from 111 cities on. Gaps 0.08 to 3.5%, code253 9.3%, td316.10 below 0.01%.
- **Against ticket 08** (its own times, not rerun): ftv38 took 1.3 s, now 0.13 s, of which 0.1 s is the heuristic; ftv44 was not proven within 1 s, now 0.15 s.
- Random matrices are the easiest kind: all 15 proven, up to 200 cities in about 1 s.
- **Correct:** every proven cost equals the published optimum. For the 45 generated symmetric instances the reference is LKH's best of 10 runs, not a proof; all proven ones match it. No lower bound exceeded a known optimum.
- **Start tour:** it was already optimal on 37 of 40 TSPLIB instances and 26 of 30 uniform and clustered ones, but on none of the 15 random matrices and only 26 of 58 asymmetric instances (measured against the proven or reference cost).
- **60 s:** only three open instances were tried. ftv110 was proven after 25 s and pr136 after 19 s. kroA200 was not, and its lower bound had not moved from the root's (gap 1.04%).
- Tuning used 11 of these 143 instances (TSPLIB and `forftp`); the generated ones are fresh seeds.

**What the extras add** (trial branching, 11 instances of 48 to 200 cities, 3 s limit, one switched off at a time; unproven counts as 6 s)

| Setup | Proven | Mean |
|---|---|---|
| Everything on | 10 | 1.14 s |
| No excluding, no requiring | 1 | 5.70 s |
| Excluding, but no requiring | 10 | 1.28 s |
| No assignment start | 10 | 1.18 s |
| Prices carried over from the last part instead of the parent | 10 | 1.02 s |

- Carrying prices over helped most on ftv70 (0.69 s instead of 1.75 s). It was measured after the final series, which ran without it.
- **Heuristic start:** eight instances were solved from both starts. Without the heuristic, kro124p was not proven in 4 s, against 0.2 s with it, and the other seven took 1.2 to 6 times as long. Counting the heuristic's own 0.1 to 0.2 s, it still paid off on six of the eight, but not on E50.3 (0.10 s against 0.006 s) and ry48p. So small instances should get a much shorter heuristic solve than 0.1 s.

**Start tour or bound?** 15 asymmetric instances left open in the final series, solved again with LKH's tour as the start (8 s limit). Our own start was not optimal on any of them.

- LKH's tour was optimal on 9. Of these, rbg358, rbg403 and rbg443 were then proven at the root in under 0.1 s, disk100.1 in 3.8 s and rtilt100.1 in 5.5 s. atex5, crane100.2, stilt100.1 and ftv160 stayed open: there the bound is too weak.
- LKH's short run (3 runs, 200 trials) missed the optimum on rbg323 and on all five `dc` instances, so these say nothing.

**Margin.** With excluding against the incumbent, the smaller margin matters less than ticket 08 suggested. On 360 small instances with fractional costs, two thirds of them with half the connections missing (1e9), both margins proved everything; the smaller one needed between 4% more and 15% fewer parts per group. Its real gain is that it needs neither the matrix nor an incumbent.

**Large coordinates**

Uniform cities, root only, no matrix, edge limit 5 million, one run each:

| Cities | Root | Edges left | Gap | Memory (at most) |
|---|---|---|---|---|
| 1,000 | 1.1 s | 81,640 (82 per city) | 0.96% | 23 MB |
| 2,000 | 2.3 s | 409,080 (205 per city) | 0.83% | 100 MB |
| 5,000 | 13.4 s | over 5 million | 0.87% | 48 MB |
| 10,000 | no bound in 30 s | - | - | 53 MB |

- The number of edges left grows much faster than the number of cities, because the gap in absolute cost grows with the size while the edges get shorter. Branching is hopeless well before memory for a matrix runs out.
- **Failure to learn from:** at 10,000 cities the ascent used up the 30 s before all pairs had been checked once, so there was no valid bound and the prototype reported 0. The root must reserve time for that check.
- A repeat at 10,000 cities with a shorter ascent did not get its turn before the deadline, so sizes from 10,000 are not measured.

## Assumptions

Decided without asking, as instructed:

- TSPLIB instances were downloaded over HTTPS, because plain HTTP timed out. 40 instances up to 200 cities, instance data only.
- `portcgen` puts 100 cities in a cluster, so small instances would have a single one. A copy with 10 cities per cluster was used instead (`bench/work/t16/portcgen10.c`).
- 10 s results count the heuristic's time, and "within 10 s" means heuristic plus exact solve.
- EnforceSparse picks, among the free edges of the best 1-tree, one at the city with the fewest edges left. EnforceMaxRC picks the one whose removal raises the bound most. Shutler's rule picks the edge whose share among the 1-trees of the second half of the ascent is closest to one half. The original papers were not read (see ticket 03).
- The self-test stops at 11 cities for clusters far apart; other kinds go up to 14.

## Not covered

- No real road matrix: none is available.
- 60 s runs on only three instances, instead of all that were open after 10 s. The share proven within 60 s is therefore unknown.
- One run per instance, 1 to 4 seeds per generated size. Shares per size are rough.
- The binary of ticket 08 was saved as the baseline but not timed on this set of instances.
- The margin was not compared at more than 30 cities.
- Path costs at 50 to 100 cities were not checked against another solver; only up to 11 cities.
- The times up to 11 cities used a root ascent of 100 steps, not the 10,000 of the final setup. Dynamic programming wins either way.
- Merging two fixed ends into one city on asymmetric matrices, as ticket 17 does, was not tried; it could replace the locked edge there.
- Concorde was not used for checking; LKH and published optima were enough.
- Not explained: why clusters far apart need so many parts even at 11 cities, beyond the bound being poor relative to the small distances inside a cluster.
