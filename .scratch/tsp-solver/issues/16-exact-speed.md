# Make exact solve fast and see what sizes it proves

Type: prototype
Status: open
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
