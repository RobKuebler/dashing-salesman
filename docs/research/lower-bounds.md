# Lower bounds without linear programming

Research for ticket 03, 2026-12-22.

How to read the evidence:

- **[abstract]**: only the abstract or a catalogue record was read.
- **[via X]**: the claim about a paper comes from source X, not from the paper itself.
- **[inference]**: our own reasoning, not a published result.
- Times come from different machines and years. Compare orders of magnitude only.

## Answer

- **Symmetric:** use the Held-Karp (HK) 1-tree bound with subgradient ascent, plus edge elimination and forcing against the incumbent. Test branching rules early: in published results they matter as much as the bound.
- **Asymmetric:** use the same 1-tree bound on the original matrix, with one multiplier for leaving and one for entering each city. It has the same best value as the HK bound on the converted instance, with n cities instead of 2n. Compute the assignment bound at the root as well, because it is exact on some strongly asymmetric instances.
- **Large heuristic solves:** the 1-tree bound gives a useful gap, but only after a final 1-tree on the complete graph.
- **Tiny instances:** no separate solver is needed. Use dynamic programming as a test oracle.

## Claims checked

| Claim from memory | Verdict |
|---|---|
| The HK bound is within about 1% of optimal on random planar instances | **Confirmed.** The optimum averages less than 0.8% above HK on many random instance types, and TSPLIB gaps are almost always below 2% ([Johnson, McGeoch, Rothberg 1996][jmr], abstract). A later chapter by two of the authors gives 0.60 to 0.80% for random Euclidean instances ([Johnson & McGeoch 1997][jm97]). |
| Branch and bound with it is routine to 50-100 cities and unpredictable beyond | **Confirmed, with a refinement.** 50 is routine. 100 is usually solved, but already erratic. With good branching, most tested instances up to about 150 were proven within a minute. Details below. |

## Symmetric: the 1-tree bound

**How it works.** A minimum 1-tree is a spanning tree on all cities but one, plus the two cheapest edges at the city left out. City weights are adjusted repeatedly to push every degree towards 2, which raises the bound ([OR-Tools source][ort]).

**The ascent matters.** One implementer reports that the plain 1-tree reaches only about 60% of the optimal cost, and 99.5% with weights ([Neto][neto]).

**Cost.** One 1-tree on a full matrix takes O(n²) with a simple Prim implementation [inference]. Prim suits the ascent better than Kruskal, because costs change every iteration and Kruskal would have to sort again ([Fages & Lorca 2012][fl], section 3.2).

**Iterations.**

- OR-Tools defaults to 28·n^0.62 iterations, based on Valenzuela & Jones 1997 ([OR-Tools source][ort]).
- Inside the search, Fages & Lorca use runs of 30 iterations. Making the count grow with n was disappointing near 100 cities. Keeping the multipliers between nodes, even after backtracking, saved much work ([Fages & Lorca][fl], section 5).

**Edge elimination and forcing.** Two tests against the incumbent, both based on the 1-tree ([Fages & Lorca][fl]; the original is [Benchimol et al. 2012][ben], abstract):

- *Marginal cost:* if adding an edge lifts the bound to the incumbent or above, delete the edge.
- *Replacement cost:* if removing a tree edge lifts the bound to the incumbent or above, force the edge.

Benchimol et al. report that this filtering can shrink instances dramatically [abstract]. More filtering is not always faster, because removing edges can disturb the ascent ([Fages & Lorca][fl], section 5).

**Elimination by exchange arguments** (Jonker & Volgenant; Hougardy & Schroeder) works without a bound. Combined with Concorde it made one large TSPLIB instance more than 11 times faster ([Hougardy & Schroeder 2014][hs]). It is not needed for the first prototype. It also needs care with locked edges, because the improving exchange might remove one [inference].

### Sizes proven

| Source | Instances | Result |
|---|---|---|
| [Held & Karp 1971][hk71] [abstract] | up to 64 cities | all solved, very small search trees |
| [Sciandra et al. 2024][gcbb], plain 1-tree branch and bound | 1,000 random Euclidean per size, 10 min limit | n=20: 100%, about 0.01 s. n=50: 100%, mean 1.65 s. n=100: 95.6%, mean 52 s over the solved ones |
| [Neto][neto], Intel 486 | TSPLIB | eil101 714 s, lin105 55 s, kroA100 10,079 s |
| [Fages & Lorca][fl], Table 3, 30 min limit | 34 TSPLIB instances, 76 to 299 cities | see below |

Fages & Lorca compare two branching rules on the same bound family:

| Instance | Benchimol et al. code | EnforceSparse branching |
|---|---|---|
| kroA100 | over 1,800 s | 52 s |
| kroB100 | over 1,800 s | 14 s |
| ch150 | over 1,800 s | 4.8 s |
| kroB150 | over 1,800 s | 669 s |
| a280 | over 1,800 s | 306 s |
| kroA200, ts225, gr229, si175 | over 1,800 s | over 1,800 s |

- With EnforceSparse, every *listed* instance up to 150 cities was proven, all but kroB150 within a minute. The table omits some TSPLIB instances of that size, such as pr76, rd100 and pr136.
- Both codes **received the optimal cost as the upper bound**, so these are proof times only. Our heuristic should usually supply that at these sizes, but it is not guaranteed.
- The two codes also differ in language and ascent details, so not all of the difference is branching.
- Above 150 cities the instance matters more than the size: pr264 took 8 s, while si175 timed out.

For scale, Concorde (which uses linear programming) solved kroA100 in 1.0 s and kroA200 in 6.6 s on a 500 MHz machine in 1999 ([Concorde benchmarks][conc]). Without linear programming we will not match it above about 100 cities.

### Branching rules worth testing

- **EnforceSparse:** take the cities with the fewest remaining options and force an edge there. Best overall in [Fages & Lorca][fl].
- **EnforceMaxRC:** force the tree edge with the highest replacement cost. It clearly beat *removing* that edge on asymmetric instances ([Fages & Lorca][fl], Table 1).
- **Shutler's rule:** branch on the edge that appears in about half of the late 1-trees. Used by [Sciandra et al.][gcbb].
- **Volgenant & Jonker 1982:** once two edges are fixed at a city, exclude its other edges ([via Neto][neto]). The original paper was not accessible, so its computational results are **unverified**.

## Asymmetric

There are three candidates, not two:

1. **Assignment bound** on the original matrix. O(n³) at the root, then O(n²) per node ([Roberti thesis][rob], sections 2.3 and 2.4).
2. **1-trees on the converted instance**, with 2n cities.
3. **1-trees on the original matrix**, ignoring direction when building the tree, with separate in and out multipliers.

**Options 2 and 3 have the same best bound.**

- Williamson proves that the best option 3 bound equals the asymmetric HK bound ([MIT TR-479][will], Theorem 3.1.4). The chapter assumes the triangle inequality, but the proof steps we read do not appear to use it [inference].
- The HK bound also survives conversion ([DIMACS ATSP chapter][atsp], section 2.1, for the three-city conversion).
- Fages & Lorca describe option 3 as equivalent to the usual scheme on a converted instance ([section 5][fl]).
- With two copies per city, contracting the locked edges turns one into the other [inference].

Option 3 is therefore the better choice: same bound, half the cities, no large constants. Each undirected pair simply uses the cheaper of its two penalised directions [inference].

### Bound quality

Shortfall of the assignment bound **below HK**, and of HK **below the optimum** ([DIMACS ATSP chapter][atsp], Tables 1.2 and 1.3). Asymmetry runs from 0 (symmetric) to 1.

| Class | Asymmetry | Assignment below HK | Optimum above HK |
|---|---|---|---|
| `coin`: city grid, mostly two-way streets | .003 to .010 | 14 to 15% | not looked up |
| `rect`: symmetric, planar | 0 | 17 to 20% | about 0.7% (from Table 1.4) |
| `ftv100` to `ftv170`: vehicle routing | .11 to .12 | 3.1 to 5.5% | 0.8 to 1.8% |
| `dc`: table compression | .001 to .010 | 0.1 to 3.8% | at most 0.03% |
| `rbg`: stacker crane | .21 to .23 | 0% | 0% |
| `amat`: random matrix | .33 | 0.05 to 0.6% | not looked up |

- Across its asymmetric classes, the chapter reports an average optimum-to-HK gap of at most 1.86%, and at most 1.79% for any real-world instance where the optimum was known.
- **For nearly symmetric, geometric or road-like costs the assignment bound is weak.** The likely reason is that cheap back-and-forth pairs satisfy the assignment without forming a tour [inference].
- Low asymmetry alone does not make it weak: the `dc` class is nearly symmetric and has small gaps.
- Real road matrices are more asymmetric over short distances than over long ones ([Rodríguez & Ruiz 2012][road]). We found no published bound comparison on real road matrices. **Measure this.**

### Solving times

CDT is assignment-based branch and bound. FT adds arborescence bounds to it ("additive bounding"). Their numbers are from Fischetti, Lodi & Toth, [via Roberti][rob], Table 2.3: 533 MHz Alpha, 1,000 s limit. The 1-tree column is EnforceSparse from [Fages & Lorca][fl], Table 1: 2.7 GHz i7, optimum given.

| Instance | Assignment gap to optimum | CDT | FT | 1-tree, option 3 |
|---|---|---|---|---|
| ry48p | 13.2% | time limit | 20 s | 0.2 s |
| ft53 | 14.1% | time limit | 0.2 s | 0.1 s |
| ftv70 | 9.4% | 3.3 s | 3.7 s | 0.9 s |
| kro124p | 6.2% | time limit | 136 s | 1.4 s |
| ftv170 | 4.5% | time limit | time limit | 155 s |
| p43 | 97.4% | time limit | time limit | 53 s |
| rbg443 | 0% | 0.1 s | 1.2 s | 27 s, using an assignment bound instead |

- CDT solved 22 of 32 instances and FT 26 of 32.
- The machine gap is large, perhaps 10 to 20 times [inference]. It does not explain CDT failing on ry48p while the 1-tree code needs 0.2 s.
- Fages & Lorca report nothing for ftv90 to ftv160, where CDT finishes in 0.7 to 94 s.
- CDT solves random matrices with up to 2,000 cities in under 3 minutes ([Carpaneto, Dell'Amico & Toth 1995][cdt], abstract). Such matrices resemble no known application ([DIMACS ATSP chapter][atsp]), so do not advertise that size.

**Evidence against 1-trees.** Williamson cites Smith, who found that assignment bounds beat subgradient *arborescence* bounds in practice ([MIT TR-479][will], section 3.1). That is a different relaxation from option 3 and an old ascent, but it is why the prototype should compute both bounds.

## A gap for large heuristic solves

**Yes.** The iterative HK approximation has been run up to about one million cities ([Johnson et al. 1996][jmr], abstract). Johnson & McGeoch expect it to be within 0.01% of the true bound ([1997][jm97], section 2.3).

- **Interpretation:** the reported gap includes the bound's own shortfall. An optimal tour on a random planar instance still shows about 0.7%, so the gap must not be presented as distance from optimal.
- **Validity:** the ascent can run on a sparse neighbour graph, but a sparse 1-tree can cost more than the true minimum. A final 1-tree on the complete graph with the best weights is required ([OR-Tools source][ort]).
- **Cost of that final pass** [inference, unmeasured]: a simple O(n²) Prim evaluates about 5·10⁹ pairs at 100,000 cities, so seconds to tens of seconds on one core. At one million it is 100 times more, which is impractical without a spatial index that handles the weights.
- **Cost of the ascent:** 28·n^0.62 gives about 35,000 iterations at 100,000 cities. A short ascent is the realistic option: still valid, only weaker.

The same weights could improve candidate edges for local search, as LKH does. That belongs to ticket 02.

## Tiny instances

Held-Karp dynamic programming takes O(n²·2ⁿ) time and O(n·2ⁿ) memory ([overview][dpw]; original: [Held & Karp 1962][dp], not read). It works for asymmetric costs unchanged.

- **Memory** [inference, 4 bytes per state]: about 38 MiB at 20 cities, 0.7 GiB at 24 and 1.5 GiB at 25.
- **Not needed in production:** plain 1-tree branch and bound already averages about 0.01 s at 20 cities ([Sciandra et al.][gcbb]).
- **Good as a test oracle:** a few lines of code, no pruning to get wrong, and it handles asymmetric costs. Use it up to about 12 to 15 cities.
- Instances with 1 to 3 cities need direct handling, because a 1-tree is degenerate there [inference].

## Fit with the endpoint modes [inference]

- **Locked edges** are simply forced edges in the 1-tree. The bound and both elimination tests stay valid.
- **Dummy city** with zero-cost edges: a good choice for the city left out of the tree. It breaks the triangle inequality, which the 1-tree bound does not need.

## Recommendation: what to prototype first

**Symmetric**

1. 1-tree bound on a dense matrix with O(n²) Prim. Long ascent at the root, then about 30 iterations per node, starting from the parent's weights.
2. Marginal-cost deletion and replacement-cost forcing against the heuristic incumbent.
3. Depth-first search, comparing EnforceSparse, EnforceMaxRC and Shutler's rule.
4. Measure on random Euclidean instances with 50, 75, 100 and 150 cities, plus kroA100, kroB100, kroB150, ch150 and si175. Report the share solved within 10 s and 60 s, not only means.

**Asymmetric**

1. The same search with in and out multipliers on the original matrix. Do not convert.
2. An assignment bound at the root. If it reaches the incumbent, stop. If it beats the 1-tree bound, use assignment-based search for that instance.
3. Measure on ry48p, kro124p, ftv70, ftv170, p43 and rbg443, plus a real road matrix.
4. Only if hard cases remain, try Fischetti-Toth additive bounding, which needs no linear programming.

**Expectation to document:** proofs are routine to about 50 cities, likely at 100, and a matter of luck beyond 150.

## Not verified

- Full texts of Volgenant & Jonker 1982, Benchimol et al. 2012, Valenzuela & Jones 1997, Carpaneto et al. 1995 and Fischetti, Lodi & Toth were not accessible.
- Later work by Isoart & Régin reports solving times reduced by an order of magnitude through structural constraints ([thesis announcement][iso], search excerpt only). Worth reading if the prototype stalls near 100 cities.
- Helsgaun's reports on the LKH ascent could not be downloaded.

[jmr]: https://www.osti.gov/biblio/416817
[jm97]: https://redmine.iam.upr.si/attachments/download/242/TSPchapter.pdf
[ort]: https://raw.githubusercontent.com/google/or-tools/stable/ortools/graph/one_tree_lower_bound.h
[neto]: https://www.cs.toronto.edu/~neto/research/research.old.html
[fl]: https://arxiv.org/pdf/1206.3437
[ben]: https://hal.archives-ouvertes.fr/hal-01099501
[hs]: https://arxiv.org/abs/1402.7301
[hk71]: https://doi.org/10.1007/BF01584070
[gcbb]: https://arxiv.org/pdf/2406.03099
[conc]: https://math.uwaterloo.ca/tsp/concorde/benchmarks/bench99.html
[rob]: https://amsdottorato.unibo.it/id/eprint/4350/2/Roberti_Roberto_tesi.pdf
[will]: https://ftp.mirrorservice.org/sites/www.bitsavers.org/pdf/mit/lcs/tr/MIT-LCS-TR-0479.pdf
[atsp]: https://archive.dimacs.rutgers.edu/archive/Challenges/TSP/papers/atspchap.pdf
[road]: https://riunet.upv.es/bitstream/10251/37058/9/articulo.pdf
[cdt]: https://iris.unimore.it/handle/11380/451190
[dp]: https://doi.org/10.1137/0110015
[dpw]: https://en.wikipedia.org/wiki/Held%E2%80%93Karp_algorithm
[iso]: https://groups.google.com/g/constraints/c/Swaf6MYlmPY
