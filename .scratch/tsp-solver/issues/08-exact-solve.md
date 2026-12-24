# Prototype exact solve and see what sizes it proves

Type: prototype
Status: resolved
Blocked by: 03, 05
Map: ../map.md

## Question

Which bound and branching rule should the spec commit to, and which sizes are proven within practical time budgets, for symmetric and asymmetric instances?

From ticket 03: compare branching rules, not only bounds; for asymmetric instances use 1-trees on the original matrix, without conversion; include a real road matrix.

From ticket 05: use the two meanings of proven optimal defined there, and mark edges as required or excluded without changing costs.

Also from ticket 05: keep proofs safe from rounding error in the lower bound, by a safety margin or by integer (fixed-point) multipliers. Decide which.

From ticket 13: `geo::prices` in `prototype-core-search/` has a working price update (subgradient ascent with spanning trees). Its tree value is not a valid lower bound, because it uses a sparse graph.

## Comments

2026-12-23, user: only make it work, on very small instances. Speed comes later, and so do large instances. The branching rule, provable sizes and the road matrix therefore move to ticket 16.

## Answer

Decided with the user on 2026-12-23: exact solve is one branch and bound for symmetric and asymmetric instances, on the original matrix, with 1-trees as the bound. Rounding is handled by a **safety margin**, not by integer multipliers. Branching rule and provable sizes are open and moved to ticket 16.

## Findings (2026-12-23)

Code: [prototype-exact-solve](../prototype-exact-solve/), about 300 lines, a third of them tests. Run `cargo run --release -- selftest` (5 s), or give it a `.mat` file or `euclid:N:SEED`.

**It works on very small instances.**

- 15,840 solves with 1 to 11 cities agree with dynamic programming, over 9 kinds of instance, among them fractional costs, duplicate cities, asymmetric costs, many ties, and half the connections missing (cost 1e9). Half start from a deliberately bad tour, because a start that is already optimal would hide a wrong bound.
- 40 random rounded instances with 12 to 20 cities also agree.
- br17, ftv33, ftv35 and ftv38 reach their published optima (39, 1286, 1473, 1530).
- Stopped early, it returns the incumbent and a lower bound that never exceeded the optimum.
- Six planted bugs that change results were all caught. Two others were harmless: one dropped only tours that had already been scored, the other scaled the sum of all prices, which is always about 0 here. So the self-test does not really check that prices are subtracted from the bound. That matters once prices come from elsewhere, such as `geo::prices`.

**Design that worked**

- Edges are marked free, required or excluded; costs are never changed. Required edges are picked first when the tree is built.
- Each city has a price for leaving and one for entering. On symmetric instances both are equal, and marks apply to both directions.
- Requiring an edge also excludes what can no longer be in the tour. A part is dropped only when its bound reaches the incumbent, no 1-tree exists, required edges close a cycle too early, or its only tour has been scored.
- Branching requires or excludes a tree edge at a city with too many edges. This is the simplest rule, not a chosen one.

**Why a margin**

- It is needed: without it, a bound of 1962.0000000000002 appeared where the optimum is 1962. Rounded up for whole-number costs, that becomes 1963 and could prove a wrong tour.
- Fractional costs need a margin in any case, so integer multipliers would be a second mechanism.
- The prototype subtracts 8 n² × machine epsilon × (largest cost + largest prices). That is derived from the number of additions and generous. It never makes a proof wrong, but one very large cost in the matrix can delay it: with missing connections at 1e9 and fractional costs, up to 11 cities took 15.7 nodes on average, against 2.6 without them. Whole-number costs are affected once the margin exceeds 1, at a largest cost of roughly 6e11 with 30 cities. Ticket 16 can try scaling it by the costs of the chosen edges only.

**Not covered**

- Speed. As an impression only: random instances up to 30 cities took under 0.2 s and ftv38 1.3 s; ftv44 was not proven within 1 s (gap 8.5%). It starts from a nearest-city tour, without our heuristic solve.
- Endpoint modes. Locked edges should fit as edges required from the start, but that was not tried.
