# Fastest known local search techniques

Type: research
Status: resolved
Blocked by: none
Map: ../map.md

## Question

Which heuristic gives the best tour per time budget for 1,000 to 100,000 cities on one core?

- Compare 2-opt + Or-opt, Or-2opt, Or-3opt, Lin-Kernighan and LKH-style moves, and EAX, by quality at a fixed time.
- Starting tours, candidate sets (nearest, quadrant, Delaunay, alpha-nearness), don't-look bits, localized perturbation with undo.
- Array versus two-level list versus splay tree: measured crossover sizes and why.
- Which moves work on a converted instance with locked edges?

## Answer

Full findings with sources: branch `research/local-search`, read with `git show research/local-search:docs/research/local-search.md`. Almost all timing evidence is 15 to 25 years old; several papers were only available as abstracts.

- **Prototype first:** one chained local search with Lin-Kernighan-style moves of configurable depth (3 to 5), short candidate lists, a first-in first-out queue of dirty cities, and local double-bridge kicks with undo. Tune on uniform and clustered instances: on clustered 10,000 cities, iterated 3-opt beat chained LK.
- **Published quality** at about equal time, uniform 100,000 cities: chained LK 0.92% above the Held-Karp bound, iterated 3-opt 1.35%. LKH with Delaunay candidates was slightly better than chained LK. EAX is far too slow at this size (about 13 h to reach 1%).
- **Starting tours**, above the bound: greedy edge matching 14-15%, cheapest insertion about 22%, nearest neighbour 23-26%, space-filling curve about 35%. Greedy edge matching also gives the best finish after 2-opt or 3-opt.
- **Scaling:** nearest neighbour and cheapest insertion can reach 100,000 cities with the same tour up to ties; k-regret in practice cannot (the last two are reasoning, not published).
- **k-regret:** no published TSP measurement found. Own throwaway test (20 instances, 1,000 cities): 7-8% shorter than greedy edge matching as built, but 1.6-2.2% longer after 2-opt + Or-opt. For k > 2 that test summed the regrets over positions 2 to k, while the user's article uses only the k-th; for k = 2 they are the same.
- **Swap:** no improving swap in 160 tours already optimised by 2-opt + Or-opt (own test).
- **Array versus two-level list:** on old hardware the list won for LK from about 3,000 cities (1.6 vs 1.2 s; 242 vs 44 s at 86,000). About 96% of those reversals were undone trial steps, so a search that writes only accepted moves may favour arrays (inference). 2-opt and 3-opt tolerate arrays to about 100,000. Splay trees: only from about 1 million.
- **Reversal:** must be allowed to reverse the other side instead and flip orientation; worth about 40x at 86,000 cities.
- **Converted instances:** a pure 2-edge move is never feasible, because of the forbidden edges, not the locked ones; so 2-opt still works with fixed endpoints. The only feasible pure moves of up to 4 edges are the non-reversing segment swap and the double bridge.
