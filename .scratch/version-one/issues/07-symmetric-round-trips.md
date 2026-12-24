# 07: Symmetric round trips from 15 cities

**Spec:** [sections 4 and 5](../../tsp-solver/spec.md), without city prices, route kicks and paths. Reasons: design tickets [07](../../tsp-solver/issues/07-core-search.md) and [09](../../tsp-solver/issues/09-tour-structure.md).

**What to build:** `solve` finds very good round trips for symmetric instances of any size within the time budget, for coordinates and for matrices. This is the first complete heuristic solve. Tickets 08 to 10 improve and extend it.

**Blocked by:** 06

**Status:** ready-for-agent

- [ ] The solve runs through candidate set, greedy start, local search and local kicks as in section 5. Without prices, the coordinate candidates are 2 per quadrant, filled up with the nearest.
- [ ] Matrix candidates come from the spread-out selection.
- [ ] The search uses the tour only through the small interface in section 4: `next`, `prev`, positions, the city at a position, applying a whole move, and undo.
- [ ] The kind of instance is resolved at compile time, so plain symmetric round trips never pay for features added later.
- [ ] Cities given as coordinates are renumbered along a Hilbert curve internally. Results use the user's numbers.
- [ ] The solve keeps to the time budget. If the budget is too short for the starting tour, it finishes and returns that tour.
- [ ] The internal fixed-kicks mode gives the same result twice for the same seed.
- [ ] Tests check every move and undo against a full recalculation.
- [ ] The search, called directly on instances small enough for dynamic programming, passes the quality limit in section 11 ("Search quality on small instances").
- [ ] The special cases from section 11 end properly, including all cities in one place.
- [ ] Symmetric round trips from 15 cities on no longer raise the temporary error. Ctrl-C works during setup and search.
