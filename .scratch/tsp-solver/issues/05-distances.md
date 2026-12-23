# How distances are represented

Type: grilling
Status: resolved
Blocked by: none
Map: ../map.md

## Question

Are costs integers or floating point, and are they computed on demand or stored?

- Which number types does the user pass, and which does the search use internally?
- What does "proven optimal" mean when costs are floating point?
- How are forbidden edges and locked edges represented without overflow?
- How does a dummy city work with coordinate input and candidate sets, given that it has no coordinates?
- Do rivals need integer costs, and does a fair comparison therefore need the same rounding? (See ticket 01.)
- Which coordinate metrics are supported?

Raised by ticket 01:

- Must the search optimise TSPLIB's rounded integer distances natively? Without that, results cannot be compared with published optima.
- What is the size limit for matrix input, and therefore for asymmetric instances? At 100,000 cities a matrix takes 20 GB at 16 bits and 40 GB at 32 bits.
- How are candidate sets built for matrix input, where there is no geometry to use?

## Answer

Decided with the user on 2026-12-22. Nothing here was measured; the speed of `f64` costs and matrices, and the time to scan a matrix, are for the prototypes to check.

- **Number type:** all cost arithmetic uses `f64`, whatever the user passes. It holds whole numbers up to 2^53 exactly, so whole-number instances need no second code path. A move counts only if it gains more than a small tolerance, so rounding noise cannot make the search loop.
- **Metrics:** plain Euclidean (default), rounded to nearest (TSPLIB `EUC_2D`) and rounded up (`CEIL_2D`), computed on demand and optimised natively. The metric is chosen at compile time. Other TSPLIB formulas (`GEO`, `ATT`) go through a matrix. No great-circle distance in version one: the docs tell users to project latitude and longitude first, or pass a matrix.
- **Matrix size:** tuned and tested up to 10,000 cities, also for asymmetric instances. No hard limit; the docs list the memory needed.
- **Matrix storage:** always `f64`; other number types are converted (10,000 cities take 800 MB). A smaller format only if a prototype shows a clear gain. Copying or borrowing an `f64` matrix is ticket 10.
- **Unusual costs:** `NaN`, infinite and negative costs are rejected with a clear error. For a missing connection the user enters a large finite cost.
- **Proven optimal:** with whole-number costs (rounded metrics, or a matrix of whole numbers) and tour totals below 2^53, no cheaper tour exists; a branch can be dropped once its lower bound shows that no tour at least 1 cheaper remains. That test must allow for rounding error in the bound itself, whose multipliers are fractional (see ticket 08). With fractional costs, no tour is cheaper by more than one billionth of the incumbent's cost. The solver detects which case applies, and the docs state both.
- **Candidate sets from a matrix:** scan each row and keep the cheapest few. Asymmetric instances keep two lists per city: cheapest to go to and cheapest to come from. Length and any smarter selection are ticket 07.
- **Endpoint modes:** fixed start and end: a locked edge between them, whose cost is left out of the reported cost, the lower bound, the gap and the one-billionth test. On asymmetric instances locks have a direction: end to start, and dummy to start. Fixed start, free end: a dummy city locked to the start, at zero cost to every city. Both ends free: the dummy without a lock. The dummy stays out of the neighbour search; every city gets it as a candidate in place of its dearest one. The asymmetric search without reversals changes the matrix instead (ticket 17). `lower_bound()` needs neither a locked edge nor a dummy city (ticket 18). This is compiled separately, so round trips do not pay for it.
- **Locked edges:** an explicit check; the search never removes one. No negative costs.
- **Forbidden edges:** not needed in the heuristic solve. They were meant for converted instances, which ticket 14 dropped. Exact solve marks edges as required or excluded without changing costs.
- **Rivals:** on public instances every solver optimises the same rounded distances, and our own scorer computes all lengths. OR-Tools and fast-tsp get them as whole numbers. fast-tsp is left out where a distance exceeds 65,535 or its matrix does not fit in memory.
