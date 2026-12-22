# Which named heuristics users can choose

Type: grilling
Status: open
Blocked by: 02
Map: ../map.md

## Question

The user wants these heuristics in the library, as described in their own articles:

- Constructive: nearest city, greedy (cheapest) insertion, k-regret insertion (default k = 2). Each has a variant that tries every starting city and keeps the best. ([simple heuristics](https://robert-kuebler.de/writing/simple-heuristics-for-the-traveling-salesman-problem-in-python/), [regret](https://robert-kuebler.de/writing/regret-heuristics/))
- Improvement: swap (exchange two cities) and 2-opt, each taking the best move per step until none helps. ([improvement heuristics](https://robert-kuebler.de/writing/improvement-heuristics-for-the-traveling-salesman-problem-in-python/))
- Not wanted: convex hull. The articles also mention random tours (as a comparison), 3-opt and Lin-Kernighan.

To decide:

- Can users select each one by name, or are they only internal building blocks of the default solve?
- Which can produce the starting tour of the default solve? (Quality and speed are measured in ticket 07.)
- As written, the insertion methods take O(n^3) time or slightly more, and trying every start adds a factor n. Do we need versions that scale to 100,000 cities, and may those give slightly different tours?
- Best move per step as in the articles, or a faster rule such as first improvement with neighbour lists?
- Do they run directly on asymmetric instances? Insertion does; 2-opt does if the cost of the reversed stretch is recomputed.

The user's own slow Python implementations, usable as a reference for tests on small instances: [RobKuebler/algorithms](https://github.com/RobKuebler/algorithms/tree/main) (the simple, improvement and regret notebooks). The repository has no licence file, but the user is its author.

Use them as a reference for symmetric instances only. On asymmetric ones, `swap_step` counts the edge between two neighbouring cities twice, so its length is off by d(j,i) - d(i,j), and `two_opt_step` needs its two commented-out lines.

From ticket 02: k-regret cannot in practice scale to 100,000 cities, swap adds nothing after 2-opt + Or-opt, and greedy edge matching is the best start for the default solve. So the open choice is whether the user's heuristics ship as selectable methods next to it.

From ticket 07: the default solve starts from greedy edge matching. No starting tour gave a consistently better final tour. Build times at 10,000 cities: nearest city about 4 ms, 2-regret insertion 2.5 to 2.9 s, cheapest insertion 28 s or more. The insertion versions there cache positions and take about O(n^2).
