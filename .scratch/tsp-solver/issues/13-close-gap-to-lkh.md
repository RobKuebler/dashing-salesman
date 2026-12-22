# Close the gap to LKH

Type: prototype
Status: resolved
Blocked by: 07
Map: ../map.md

## Question

Which additions to the search from ticket 07 bring it closest to LKH, and are they worth their complexity in version one?

Where it falls behind (table in ticket 07):

- Circuit layouts: 0.59% on xmc10150 after 60 s, against 0.05% for LKH and 0.27% for linkern.
- Clustered cities: 1.54% on C10k.0 after 10 s, against 0.48%.
- Above 85,000 cities linkern is ahead at every budget measured.

To try, in this order:

1. Better candidates (for example ranked with 1-tree bounds, which the exact solve needs anyway) together with deeper moves. Deeper moves alone did not pay off in ticket 07.
2. Combining several good tours into one.

Working rules:

- Start from `prototype-core-search/`, and tune on generated instances, not on the benchmark ones. Add a circuit-like tuning instance; ticket 07 had none.
- Use several seeds: one clustered tuning instance was misleading in ticket 07.
- Keep the 1.5 GB memory cap. An earlier run without it used up the machine's RAM.
- Take ideas from papers. LKH's licence does not allow copying its code.

## Answer

Decided with the user on 2026-12-23: **version one gets city prices from spanning trees, for the search and for choosing candidates. Merging several tours and deeper moves are left out.** The rest of the design from ticket 07 stays. Kick length, aimed kicks and starting temperature are tuning details, not part of the decision.

Against the three gaps in the question:

- **Circuit layouts:** much closer on xmc10150 (0.59% to 0.13% at 60 s), ahead of linkern from 10 s, still behind LKH and fast-tsp. pla85900 stays clearly behind linkern.
- **Clustered cities:** better at 100,000, not solved at 10,000. That is ticket 15.
- **Above 85,000 cities:** ahead of linkern on C100k.0, about level on E100k.0, behind on pla85900.

## Findings (2026-12-22)

Code: [prototype-core-search](../prototype-core-search/). All runs: [bench/results.md](../bench/results.md), solvers `proto-price` and `proto-merge`. New tuning instances: `bench/circuit.py`.

Benchmark, median % above the optimal or best known tour. 3 seeds, but 2 above 85,000 cities and for merging; no 300 s runs.

| Instance | Budget | Ticket 07 | With prices | LKH | linkern | fast-tsp |
|---|---|---|---|---|---|---|
| pcb3038 | 1 / 10 / 60 s | 0.27 / 0.16 / 0.03 | 0.30 / 0.07 / 0.02 | 0.09 / 0.01 / 0.00 | 0.27 / 0.07 / 0.02 | 0.28 / 0.07 / 0.00 |
| fnl4461 | 1 / 10 / 60 s | 0.31 / 0.11 / 0.05 | 0.17 / 0.09 / 0.06 | 0.05 / 0.01 / 0.00 | 0.21 / 0.10 / 0.07 | 0.37 / 0.06 / 0.05 |
| xmc10150 | 1 / 10 / 60 s | 1.39 / 0.76 / 0.59 | 0.79 / 0.24 / 0.13 | 1.63 / 0.10 / 0.05 | 0.67 / 0.37 / 0.27 | 0.61 / 0.17 / 0.10 |
| E10k.0 | 1 / 10 / 60 s | 0.59 / 0.21 / 0.11 | 0.35 / 0.20 / 0.11 | 1.29 / 0.09 / 0.02 | 0.49 / 0.23 / 0.14 | - |
| C10k.0 | 1 / 10 / 60 s | 2.30 / 1.54 / 0.79 | 1.70 / 1.42 / 1.29 | 8.44 / 0.48 / 0.13 | 2.19 / 1.37 / 1.26 | - |
| d18512 | 1 / 10 / 60 s | 0.73 / 0.25 / 0.12 | 0.48 / 0.17 / 0.07 | no tour / 0.13 / 0.06 | 0.52 / 0.18 / 0.11 | 1.40 / 0.41 / 0.09 |
| pla85900 | 10 / 60 s | 1.02 / 0.57 | 0.96 / 0.48 | 1.40 / 0.22 | 0.34 / 0.22 | - |
| E100k.0 | 10 / 60 s | 0.87 / 0.41 | 0.50 / 0.25 | 1.01 / 0.21 | 0.56 / 0.26 | - |
| C100k.0 | 10 / 60 s | 2.54 / 1.50 | 1.77 / 0.97 | 6.11 / 1.04 | 2.25 / 1.34 | - |

What "with prices" is: up to 100 rounds of subgradient ascent with spanning trees on a sparse graph (3 neighbours per quadrant), at most 20% of the budget. The search uses distances plus prices; candidates are the 5 with the smallest alpha, filled up to 8 with 2 per quadrant. Also changed: 10 walk steps instead of 15, half the kicks aimed at badly placed edges, and a starting temperature of 0.1 per millisecond of budget per city, kept between 0.1 and 1. The benchmark tested these together, not one by one. In tuning, prices carried the gain; aimed kicks were within noise (0.46 against 0.50), so kicks and temperature are tuning details. The tree value here is not a valid lower bound, because it uses a sparse graph; ticket 08 can reuse the price update, not the number. About 100 lines of new code.

Tried and not worth it (tuning instances, 1 to 3 seeds):

- **Deeper moves** (5 edges), also with the better candidates; and deep search only from long edges.
- **Narrower search or cheaper kicks:** more kicks, worse tours, except on uniform cities.
- **Combining tours** by partition crossover (about 80 lines): two tours had only 6 to 25 separable groups of differences, most of them refused. Five runs plus merging at 60 s gave 0.20 / 0.15 / 1.33 on xmc10150 / E10k.0 / C10k.0, never better than one run. This simple version did not pay off; that does not rule out combining tours in general. On tuning instances at 60 s it did better on clustered and circuit cities (0.31 against 0.60 on average, one seed each) and it helped at 3,000 cities, where one hotter run did as well or better. In the benchmark its runs started cooler than the single run, and all of them start from the same greedy tour. Searching the union of the tours' edges instead was neutral at 10 s and mixed at 30 s.
- **Searching regions of the tour separately:** more kicks, better on 100,000 uniform cities (0.30 against 0.39, one seed), but far worse on clustered and circuit instances. Relevant to ticket 09.

Caveats:

- C10k.0 at 60 s got worse than in ticket 07, whose seeds ranged from 0.40 to 1.41. All seeds now land between 1.21 and 1.34, merging included, so the search looks trapped in one wrong route between clusters. The cause is unknown. Starting from the nearest-city tour instead did not help on the tuning instances (0.69 against 0.53 on average, 3 seeds, 10 s); starts that differ from run to run were not tested.
- Tuning percentages are relative to LKH after 60 s, which is itself about 1% off at 100,000 clustered cities. Do not compare them with the benchmark.
- Prices were tested on symmetric coordinate instances only, not on matrices or asymmetric ones.
