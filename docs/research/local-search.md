# Fastest known local search techniques

Research for ticket 02, 2026-12-22. Vocabulary follows `GLOSSARY.md`.

## Answer

For 1,000 to 100,000 cities on one core, use **one starting tour, then a chained local search**: Lin-Kernighan-style moves (up to about 5 exchanges deep) over short candidate lists, a queue of "dirty" cities, and small localized double-bridge kicks that are undone when they do not help.

- LKH-style search is the quality leader and, given cheap candidate sets, also holds up at equal time. Its default preprocessing is what makes it slow.
- EAX gives the best final tours but needs hours to reach even 1% at 100,000 cities.
- 2-opt + Or-opt is a stepping stone. No primary source shows it winning at a fixed time.
- Start from greedy edge matching. Insertion heuristics, including k-regret, are slower to build and end worse after local search.
- An array is a sound first tour structure, but **the published evidence says it is already slower than a two-level list at 3,000 cities**. That evidence is from 1990s hardware. No modern crossover measurement was found.

## How to read the numbers

- **HK** = percent above the Held-Karp lower bound. The optimal tour itself sits about 0.6-0.8% above HK on random uniform instances ([JM97], p. 78). **BK** = percent above the best known tour.
- **[OLD]** = 1990s to 2005 hardware. **[MID]** = 2010 desktop CPU. **[MODERN]** = 2019 or later. Seconds are only comparable within one table and are not rescaled here.
- DIMACS times ([STSP], [ATSP]) are normalized to a 500 MHz Alpha.
- **Own check** = a throwaway program run for this ticket on the i5-10300H. The code is not in the repo.

## Quality at a fixed time

### Single descent, 100,000 cities [OLD]

[STSP], tables 1.10 and 1.12. Percent HK / seconds:

| Method | Uniform | Clustered |
|---|---|---|
| 2-opt (JM) | 4.8 / 10.7 | 10.7 / 12.4 |
| 2.5-opt (Bentley) | 4.7 / 10.2 | 8.2 / 12.0 |
| 3-opt (JM) | 3.0 / 12.3 | 6.9 / 14.9 |
| Lin-Kernighan (JM) | 2.0 / 22.8 | 3.6 / 173 |

3-opt costs barely more than 2-opt and is much better.

**Or-opt:** the same chapter (pp. 45-46) judges Or-opt no longer a serious competitor to neighbor-list 3-opt, and says nobody submitted one. That is the authors' judgement, not a measurement. 2.5-opt (moving a single city) is the closest measured proxy. **Or-2opt and Or-3opt: no primary measurement found. Unverified.** *Own check:* 2-opt + Or-opt from greedy lands at very roughly 3-4% HK at 1,000 uniform cities (scaled from greedy's published excess), between published 2-opt (4.9) and 3-opt (3.1).

### Repeated search [OLD]

[STSP], tables 1.15 and 1.16. Percent HK / seconds. N = one kick per city.

| Method | Uniform 10K | Uniform 100K | Clustered 10K | Clustered 100K |
|---|---|---|---|---|
| Iterated 3-opt, 10N kicks | 1.29 / 73 | 1.35 / 868 | 1.62 / 102 | 2.02 / 948 |
| Chained LK, N kicks (ACR) | 0.92 / 49 | 0.92 / 933 | 1.82 / 142 | 1.78 / 2830 |
| Chained LK, N kicks (Concorde) | 0.90 / 64 | 0.92 / 912 | 2.09 / 206 | 1.93 / 3110 |
| Chained LK, 10N kicks (Concorde) | 0.83 / 597 | 0.81 / 8500 | 1.83 / 2010 | 1.68 / 29900 |
| LKH, one descent | 0.83 / 862 | - | 3.32 / 768 | - |
| LKH, N/10 trials | 0.69 / 1830 | - | 1.05 / 1780 | - |

- At near-equal time, chained LK clearly beats iterated 3-opt on uniform instances.
- On clustered 10K the order flips: iterated 3-opt is both better and faster. Search depth should be a tuning parameter in the prototype, not a fixed choice.
- Repeating from fresh starting tours is much worse than kicking the incumbent, and falls further behind with size ([JM97], table 15).

### Newer comparisons

- **LKH vs Concorde's chained LK at equal CPU time [MID]:** LKH was worse on only one of 49 DIMACS instances, using Delaunay candidates and *no* subgradient step. Both reach roughly 0.2-0.3% BK on uniform 100K; that run takes on the order of 100 s on an i7 930 ([POP], read off figures 1 and 2). The paper's printed time formulas disagree with its own figure 1, so do not quote them.
- **LKH move depth [OLD]:** one trial of 5-exchange moves on uniform 100K gives about 0.80% HK in 85-90 s on a 2.7 GHz G5. Depth 4 or 5 is the best quality/time trade-off at 10K ([KOPT]). *Unverified:* whether those times include building candidates.
- **LKH vs a 2-opt-based ant colony [MODERN]:** on six 100K-200K art instances, LKH reaches 0.026-0.035% BK in 3.6-7.9 h. The ant colony reaches 0.63-0.97% BK in 0.30-0.86 h, but on **8 cores**, so it is not a one-core result ([FACO], table 4).
- **EAX [MID, 2.93 GHz Intel Westmere]:** on mona-lisa100K the main stage needs 12.8 h to reach 1% and 65.6 h to reach 0.01%. With its second stage it ends near 0.0001% ([PEAX], tables I and III). Best quality, hopeless early behaviour at this size.
- At 500-2,000 cities, EAX and a restarting LKH are close rivals for reaching the optimum ([HEINS]). The sources read here do not settle EAX against chained LK at *short* budgets on small instances.

## Starting tours

### Quality and build time [OLD]

Random uniform planar instances, percent HK and seconds at 100,000 cities, from [STSP]:

| Heuristic | Excess | Time | Source |
|---|---|---|---|
| Space-filling curve | 35% | 0.24 | table 1.6 |
| Nearest neighbor | about 23-24% (26% at 1,000) | 0.5-2.2 | figure 1.6, table 1.7 |
| Cheapest insertion | about 22% in the limit | about 25 s on a slower 196 MHz MIPS, not normalized | pp. 30-31; raw file [CI] |
| Quick-Boruvka | about 15% | 1.1 | p. 26, table 1.7 |
| Greedy edge matching | about 14-15% (17-18% at 1,000) | 4.1-5.1 | p. 26, table 1.7 |
| Farthest insertion | 13.4% | 27.7 | table 1.9 |
| Savings | 12.1% | 3.1 | table 1.9 |
| k-regret insertion | **unverified, see below** | - | - |

Everything is worse on clustered instances: nearest neighbor about 30%, greedy about 21%, space-filling curve 77% at 100K (figure 1.6, table 1.6).

**k-regret insertion.** No primary TSP measurement was found. Beware a name clash: Hassin & Keinan's "cheapest insertion with regret" may *remove* a city again while building. It is a different method. It cut the average error on TSPLIB instances below 4,000 cities from 16.4% to 11.8% above optimal, for about 70% more time ([HK]).

*Own check*, 20 random uniform instances of 1,000 cities. Tour length relative to the greedy tour, then after 2-opt + Or-opt (10 nearest candidates, first improvement) relative to the best result:

| Start | Start length vs greedy | After 2-opt + Or-opt vs best |
|---|---|---|
| Greedy edge matching | - | **best** |
| Nearest neighbor | +6.2% | +0.8% |
| 3-regret insertion | -8.0% | +1.6% |
| 5-regret insertion | -6.8% | +1.8% |
| 2-regret insertion | -7.8% | +2.2% |
| Random | +1,800% | +2.2% |
| Space-filling (Hilbert) | +17.6% | +3.1% |
| Cheapest insertion | +3.3% | +3.2% |

Regret here is the sum over j = 2..k of (cost of the j-th best position minus cost of the best), largest first. The differences between k = 2, 3 and 5 are too small to rank.

So k-regret builds clearly better tours than greedy (roughly 8% HK, by scaling from greedy's published 17-18%), **but is a worse start**. This is one small experiment with one simple local search, not a published result.

### Better start does not mean better finish

- Published at 1,000 cities, percent HK after 2-opt / after 3-opt: greedy **4.9 / 3.1**, nearest neighbor 6.6 / 3.6, random 7.9 / 3.8, savings 8.5 / 5.0 ([JM97], table 4). Savings has the best starting tour and the worst finish. The authors' explanation: a start needs some fixable defects.
- Greedy also beats farthest insertion as a start for 2-opt and 3-opt ([JM97], p. 22; [STSP], p. 45).
- For chained LK the start matters less. Greedy, Christofides and Quick-Boruvka are about equal; random and nearest neighbor are worse ([ACR], table 4).
- A space-filling curve is a poor start for chained LK: 34 s against 22-24 s to reach the same target ([LKR], table 2.19).
- No published comparison was found for cheapest insertion as a start for LK.

### Scaling to 100,000 cities

"Same tour" means the same as the naive version, up to ties.

| Heuristic | How to scale | Same tour? |
|---|---|---|
| Nearest neighbor | k-d tree or grid with deletion of visited cities; about N log N in practice ([STSP], p. 24) | Yes, if the search widens until it finds an unvisited city. Truncated neighbor lists need that fallback |
| Greedy edge matching | k-d tree plus a lazily updated priority queue holding each city's nearest eligible partner ([STSP], pp. 24-25) | Yes. Published implementations differ only by tie-breaking (p. 29) |
| Cheapest insertion | Heap with one entry per tour edge: its cheapest outside city. Find that city with a range search around both ends ([STSP] says geometry can be exploited, p. 30, without details) | Yes with an unbounded range search: for a fixed edge the best cost can only rise as cities are used up, so lazy updates are safe *(own reasoning)*. No with fixed-length neighbor lists |
| k-regret insertion | Per-city list of the k best positions among nearby tour edges, refreshed locally | **No**, in practice. A city's regret can go up *or* down after an insertion, so lazy heap updates are not safe, and distant positions must be cut off *(own reasoning, unverified)* |

Recomputing everything at each step costs N^3 for cheapest insertion. Caching best positions with a heap brings it to about N^2 log N, which is still too slow at 100,000 cities.

### First or best improvement

- For 2-opt: from a **random** start, first improvement gives better tours. From a **greedy or nearest-neighbor** start, best improvement is better and faster on average ([HM], abstract only).
- A 2025 re-study finds that such dominance claims do not carry over to other settings and that no general rule exists ([AMRJ], abstract only).
- At scale the question changes. Neighbor-list codes never scan the whole neighborhood. Johnson & McGeoch take the first improving move but look at promising candidates first ([JM97], p. 27). Bentley collects up to 8 improving moves and applies the best ([DRES]).
- Our choice, not a published result: **best move per city over its candidate list**, then apply it. Full best improvement over all cities is not viable at 100,000.

### Swapping two cities

It adds nothing measurable. A swap of non-adjacent cities replaces up to four edges and equals two single-city moves; a swap of neighbors is a 2-opt move. No published measurement on top of 2-opt + Or-opt was found. *Own check:* in 160 local optima of 2-opt + Or-opt at 1,000 cities, a full search over all swaps found **zero** improving ones. A brute-force length check on 20 more optima at 300 cities also found none. Skip it.

## Other building blocks

### Candidate sets

| Set | Evidence |
|---|---|
| k nearest | Fine on uniform instances (k = 10: 31.7 s to target). Misses links between clusters ([LKR], p. 31, table 2.13) |
| Quadrant | More robust on clusters. 3 per quadrant: 31.9 s ([LKR], table 2.13) |
| Delaunay | Fastest in the same test at 26.8 s, and very sparse ([LKR]). For long runs, 3 per quadrant was more reliable ([ACR], p. 89) |
| Alpha-nearness | Five neighbors contain 99.5% of the best tour's edges on E10k.0 ([KOPT]). Preprocessing grows about quadratically and is impractical above 100K ([POP], figure 3 and conclusions) |
| POPMUSIC | About n^1.6 and needs no coordinates. Building took about 325 s on uniform 100K [MID] ([POP], table 1). Recommended by LKH's author for large instances ([RPG]) |

- On clustered instances LKH itself needs quadrant neighbors: 4 alpha + 4 quadrant gives better tours than 5 alpha ([KOPT]).
- For 2-opt and 3-opt, 20 quadrant neighbors is a good length. Cutting to 10 saves 10-20% time but costs 1% or more in length ([STSP], p. 45). LKH's lists are shorter, around 5.
- **Matrix input is weaker.** Without coordinates, Concorde's chained LK was on average 2.6% worse on clustered instances up to 10K ([POP], pp. 3-4).

### Don't-look bits

Keep them, as a first-in first-out queue: 22.1 s against 29.9 s for a stack and 33.3 s for a priority queue ([LKR], table 2.18). After a move, wake only the endpoints of changed edges (table 2.16). After a kick, also wake their candidates and about 10 tour neighbors (table 2.17).

### Localized kicks with undo

- On usa13509, well-tuned local double-bridge kicks need 22-24 s where random ones need 100 s ([LKR], table 2.20).
- Below about 10,000 cities the picture can reverse: local kicks hit the time limit in 17 cases, random kicks in 2. The authors switch at 10,000 ([LKR], p. 39).
- A short random walk on the candidate graph picks kick edges as well as geometric methods do ([ACR], table 3). It needs no coordinates, so it also suits matrix input.
- Undo: keep one array tour and replay the flips backwards when a kick fails. This was slightly faster than keeping a second copy ([LKR], p. 18).

## Array, two-level list or splay tree

Same search, same operations, only the structure changes. Seconds to reach 1% above a lower bound, 500 MHz Alpha [OLD] ([LKR], section 2.3):

| Structure | 3,038 cities | 13,509 | 85,900 |
|---|---|---|---|
| Array, always reverses the given side | 7.2 | 246.6 | 10,422 |
| Array, reverses the shorter side | 1.6 | 21.5 | 242 |
| Two-level list | **1.2** | **10.1** | **43.9** |
| Splay tree | 1.5 | 12.7 | 50.5 |

- **Why:** an array flip costs time proportional to the shorter side. That side averaged 76, 195 and 608 cities, and flips took 51%, 74% and 88% of the array runs. A two-level list needs about the square root of N per flip, for slightly dearer `next`, `prev` and `between`.
- **Caveat: about 96% of those flips were undone** (4.93 of 5.11 million at 85,900 cities; [LKR], table 2.2). That search writes every tentative step to the tour. A search that evaluates with `next`, `prev` and `between` and writes only accepted moves would avoid most reversals, which should push the crossover to larger sizes *(own inference, unmeasured)*.
- The authors call arrays adequate up to about 10,000 cities: simple and good enough, not fastest.
- The Fredman et al. numbers, as reprinted in [GRG] table 2, agree for LK on random instances: arrays are about 1.2x slower at 1,000 cities, 2.3x at 10,000 and 16x at 100,000.
- At 5 million cities, binary trees were nearly 2x faster than two-level lists ([LKR], p. 28). The Fredman et al. abstract says splay trees catch the other trees only near 1,000,000 ([FJMO]).
- **Simple 2-opt and 3-opt tolerate arrays longer.** Their array penalty shows up above 100,000 cities and reaches 5-10x at 1 million ([STSP], p. 43).

**Modern evidence**

- LKH still defaults to a two-level list, with one- and three-level variants as compile-time choices ([LKHSRC]).
- A 2021 LKH variant for *small* routing instances (148 stops on average) dropped its two-level list for a linked list plus position array, because its penalty test rejects over 90% of proposed moves before the array is touched ([AMZ], section 3.2). Lesson: evaluate first, write the array only on acceptance.
- **No modern measurement of the crossover was found.**
- *Own check:* reversing a segment in a tour + position array costs about 1-4 ns per city. Applied to the roughly 10 million reversals (flips plus undos) of 608 cities in the 85,900-city run above, that is roughly 6-25 s of pure flipping. This is an estimate and says nothing about the two-level list's modern speed.

**Consequence for the interface:** `reverse` must be free to reverse the complement instead and flip the orientation. That alone was worth about 40x at 85,900 cities. Callers must not assume `next` keeps its direction across a `reverse`.

## Moves on a converted instance

The conversion joins each city's arrival and departure copy with a locked edge and forbids arrival-arrival and departure-departure edges ([ATSP], p. 19).

**A pure 2-exchange is always infeasible: confirmed.** Going round a valid tour, every unlocked edge runs from a departure copy to an arrival copy. Removing two and reconnecting into one tour reverses a segment, which joins departure to departure and arrival to arrival. Both are forbidden.

Enumerating all pure reconnections of unlocked edges on a 6-city converted tour (*own check*):

| Edges exchanged | Pure reconnections | Feasible |
|---|---|---|
| 2 | 1 | 0 |
| 3 | 4 | 1: swap two neighboring segments without reversal (includes non-reversing Or-opt) |
| 4 | 25 | 1: the double bridge |

- The usual LK step is a chain of 2-exchanges, so it passes through infeasible tours. It must be allowed to continue to depth 3 before it can accept anything.
- Double-bridge kicks work unchanged.
- The cause is the *forbidden* edges, not the locked one. On symmetric instances with locked edges for fixed endpoints, 2-opt still works; it just must not remove a locked edge.
- **Price of conversion [OLD]:** on symmetric "rect" instances with 3,162 cities, LKH went from 0.62% HK in 887 s to 2.35% in 6,244 s when run through the asymmetric route ([ATSP], table 1.4).

## Claims checked

| Claim | Verdict |
|---|---|
| Arrays beat two-level lists up to 10,000-100,000 cities | **Refuted on old hardware** for LK: the list already wins at 1,000-3,000, in searches that write tentative moves to the tour. For simple 2-opt/3-opt, arrays hold to about 100,000. Open on modern CPUs |
| Splay trees pay off only from about 1 million | **Supported**, old hardware only |
| Good local search lands within a few percent of optimal | **True for uniform geometric instances.** Clustered: 2-opt about 10% HK. Random matrices: 3-opt 31% at 1,000 and 63% at 10,000, LK 3.5% and 5.9% ([STSP], tables 1.11 and 1.14) |
| A pure 2-exchange is always infeasible on a converted instance | **Confirmed**, by proof and enumeration |

## Not verified

- Not accessible: Fredman et al. full text, the EAX journal paper, the LKH-2 report, Bentley 1992, and the full text of [HM] and [AMRJ]. Statements about them come from abstracts or from the sources named.
- [KOPT] was read as extracted text on SlideShare, not the original PDF.
- Licence note: the GA-EAX repository is marked MIT, but its README reserves all rights ([EAXSRC]). Use it for facts only.

## Recommendation: what to prototype first

Build **one** chained local search with configurable depth:

1. Greedy edge matching as the start. Nearest neighbor is a cheap second option. Offer cheapest and k-regret insertion only if they are wanted for their own sake.
2. Candidates: quadrant or Delaunay for coordinates, k nearest for matrices.
3. Array tour + position array, reversing the shorter side, with an undo log.
4. First-in first-out queue of dirty cities; best move per city.
5. LK-style moves with depth 3 to 5 and a little breadth at the first levels. Evaluate a move fully before writing it to the tour. Include the non-reversing 3-exchange, which converted instances need.
6. Double-bridge kicks chosen by a short random walk on the candidate graph; compare with random kicks below 10,000 cities.

Compare depth settings (2-opt + Or-opt, 3-opt, 5-deep) at fixed budgets on **uniform and clustered** instances of 1K, 10K and 100K. Then record the winner's operation trace and replay it on an array and a two-level list; that isolates the crossover on the target CPU. Leave alpha-nearness, POPMUSIC and EAX out until this baseline is measured.

## Sources

- [STSP]: Johnson & McGeoch, Experimental Analysis of Heuristics for the STSP (2002 draft). https://archive.dimacs.rutgers.edu/archive/Challenges/TSP/papers/stspchap.pdf
- [ATSP]: Johnson et al., Experimental Analysis of Heuristics for the ATSP (2002 draft). https://archive.dimacs.rutgers.edu/archive/Challenges/TSP/papers/atspchap.pdf
- [DRES]: DIMACS challenge results page. https://archive.dimacs.rutgers.edu/Challenges/TSP/results.html
- [CI]: DIMACS raw results for cheapest insertion. https://archive.dimacs.rutgers.edu/Challenges/TSP/CI.d
- [JM97]: Johnson & McGeoch, The Traveling Salesman Problem: A Case Study in Local Optimization (1997). https://www.cs.ubc.ca/~hutter/previous-earg/EmpAlgReadingGroup/TSP-JohMcg97.pdf
- [LKR]: Applegate, Bixby, Chvatal & Cook, Finding Tours in the TSP (1999). https://www.math.uwaterloo.ca/tsp/methods/papers/lk_report.pdf
- [ACR]: Applegate, Cook & Rohe, Chained Lin-Kernighan for Large TSPs (2003). https://math.uwaterloo.ca/~bico/papers/clk_ijoc.pdf
- [FJMO]: Fredman et al., Data Structures for Traveling Salesmen (1995), abstract seen only as a search excerpt. https://acnpsearch.tweb-dev.unibo.it/singlejournalindex/28143045
- [GRG]: Gamboa, Rego & Glover, Data structures and ejection chains (2005). https://leeds-faculty.colorado.edu/glover/fred%20pubs/348%20-%20TSP%20-%20Data%20structures%20&%20E%20Chains%20w%20Dora%20&%20Cesar%202005%20EJOR.pdf
- [KOPT]: Helsgaun, General k-opt submoves for the Lin-Kernighan TSP heuristic. https://www.slideshare.net/slideshow/koptreport/43384565
- [POP]: Taillard & Helsgaun, POPMUSIC for the TSP (2018). https://rucforsk.ruc.dk/ws/files/75890828/popmusic_for_the_travelling_salesman_problem.pdf
- [RPG]: Ammann et al., A Speed-up for Helsgaun's TSP Heuristic (2024). https://arxiv.org/pdf/2401.16149
- [HEINS]: Heins et al., Dancing to the State of the Art? (2024). https://arxiv.org/pdf/2407.03927
- [FACO]: Skinderowicz, Improving Ant Colony Optimization Efficiency (2022). https://arxiv.org/pdf/2203.02228
- [PEAX]: Honda, Nagata & Ono, A parallel GA with EAX for 100,000-city scale TSPs (2013). https://math.uwaterloo.ca/tsp/data/art/tours/GA_tsp_art.pdf
- [EAXSRC]: https://github.com/nagata-yuichi/GA-EAX
- [AMZ]: Cook, Held & Helsgaun, Constrained Local Search for Last-Mile Routing (2021). https://arxiv.org/pdf/2112.15192
- [LKHSRC]: LKH 3.0.8 source (mirror), Makefile and Flip_SL.c. https://github.com/fikisipi/elkai/tree/master/LKH-3.0.8/SRC
- [HK]: Hassin & Keinan, Greedy Heuristics with Regret. https://www.tau.ac.il/~hassin/tsp_regret.pdf
- [HM]: Hansen & Mladenovic, First vs. best improvement (2006), abstract seen only as a search excerpt. https://researchrepository.mi.sanu.ac.rs/handle/123456789/2536
- [AMRJ]: Aloise et al., First-improvement or best-improvement? (2025), abstract. https://www.gerad.ca/en/papers/G-2024-47
