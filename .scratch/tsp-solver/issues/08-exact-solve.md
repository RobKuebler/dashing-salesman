# Prototype exact solve and see what sizes it proves

Type: prototype
Status: open
Blocked by: 03, 05
Map: ../map.md

## Question

Which bound and branching rule should the spec commit to, and which sizes are proven within practical time budgets, for symmetric and asymmetric instances?

From ticket 03: compare branching rules, not only bounds; for asymmetric instances use 1-trees on the original matrix, without conversion; include a real road matrix.

From ticket 05: use the two meanings of proven optimal defined there, and mark edges as required or excluded without changing costs.

Also from ticket 05: keep proofs safe from rounding error in the lower bound, by a safety margin or by integer (fixed-point) multipliers. Decide which.

From ticket 13: `geo::prices` in `prototype-core-search/` has a working price update (subgradient ascent with spanning trees). Its tree value is not a valid lower bound, because it uses a sparse graph.
