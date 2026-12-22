# Lower bounds without linear programming

Type: research
Status: claimed
Blocked by: none
Map: ../map.md

## Question

Which lower bound should branch and bound use, for symmetric and for asymmetric instances?

- Held-Karp 1-tree bound with subgradient ascent: typical gap, cost, branching rules, edge elimination, sizes proven in published work.
- Asymmetric: the assignment bound on the original matrix versus 1-trees on the converted instance (exact solve need not use conversion). How each behaves on nearly symmetric road-like costs.
- Can the bound also give a useful gap for large heuristic solves?
- Dynamic programming or other non-LP methods for tiny instances.
