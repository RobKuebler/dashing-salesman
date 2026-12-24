# 08: City prices for coordinates

**Spec:** [sections 4 and 5](../../tsp-solver/spec.md). Reasons: design tickets [13](../../tsp-solver/issues/13-close-gap-to-lkh.md), [18](../../tsp-solver/issues/18-large-lower-bound.md) and [21](../../tsp-solver/issues/21-clustered-prices.md).

**What to build:** `solve` finds better round trips for coordinates, because city prices guide the choice of candidates and the search. Ticket 15 uses the same price routine for `lower_bound`.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] One routine builds spanning trees on a sparse graph and moves prices by the degrees, as in section 5: up to 100 rounds, steps from one mean edge down to 1% of it.
- [ ] Price rounds take at most 20% of the budget. The number of rounds is estimated from a later round, not the first.
- [ ] Candidates are the 5 with the smallest alpha, filled up per quadrant and then with the nearest. The search works on distances plus prices, and the returned cost never contains prices.
- [ ] The routine ends when all cities are in one place, and a test proves it.
- [ ] In fixed-kicks mode the number of price rounds is fixed too, so results stay repeatable.
- [ ] Matrices are unchanged: they get no prices.
- [ ] On generated uniform and clustered instances of about 10,000 cities, the median excess with prices is lower than without. The numbers are noted under `## Comments`.
- [ ] Peak memory at 1 million cities is measured and noted. The prototype needed more than 1.5 GB.
