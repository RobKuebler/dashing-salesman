# Fastest known local search techniques

Type: research
Status: claimed
Blocked by: none
Map: ../map.md

## Question

Which heuristic gives the best tour per time budget for 1,000 to 100,000 cities on one core?

- Compare 2-opt + Or-opt, Or-2opt, Or-3opt, Lin-Kernighan and LKH-style moves, and EAX, by quality at a fixed time.
- Starting tours, candidate sets (nearest, quadrant, Delaunay, alpha-nearness), don't-look bits, localized perturbation with undo.
- Array versus two-level list versus splay tree: measured crossover sizes and why.
- Which moves work on a converted instance with locked edges?
