# 06: Greedy edge matching

**Spec:** [sections 4 and 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user calls `greedy_edge_matching` on any instance and gets the result of the exact rule. With coordinates it stays fast at 100,000 cities, because a k-d tree finds the next cheapest edge. Ticket 07 uses the same code as the start of `solve`.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] The method always takes the cheapest edge that still fits, until one tour or path is left, for symmetric and asymmetric instances in all endpoint modes.
- [ ] A fixed end gets only one edge, the two fixed ends are never joined too early, and no dummy city is used. Asymmetric instances give each city at most one edge in and one out.
- [ ] The k-d tree finds the nearest cities, also per quadrant, and supports removing cities. It skips boxes that only touch the city's own x or y, as described in section 4.
- [ ] Coordinates are never turned into a matrix, and the result is the same as for the matching matrix when no costs tie.
- [ ] The k-d tree is tested against checking all pairs, including duplicates and cities on a line.
- [ ] On symmetric round trips with whole-number costs, results match a corrected copy of the user's notebook function if there is one. Everything else is checked against a brute-force version of the rule on tiny instances.
- [ ] The time for 100,000 uniform cities and for 50,000 cities on a line is noted under `## Comments`.
