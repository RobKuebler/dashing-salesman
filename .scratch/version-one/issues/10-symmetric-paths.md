# 10: Symmetric paths

**Spec:** [section 5](../../tsp-solver/spec.md), "Paths". Reasons: design ticket [17](../../tsp-solver/issues/17-endpoint-modes.md).

**What to build:** `solve` works in the three path modes for symmetric instances from 15 cities on, about as well as for round trips.

**Blocked by:** 08, 09

**Status:** ready-for-agent

- [ ] Fixed start and end, fixed start with free end, and both ends free become round trips with a locked edge, a dummy city, or both, as in the table in section 5.
- [ ] No move or kick, route kicks included, removes a locked edge. The random walks of the kicks never pass through the dummy city.
- [ ] The dummy city's candidates, its treatment in the price rounds and the greedy start follow section 5.
- [ ] Neither the locked edge nor the dummy city appears in the returned order or cost. Paths with both ends free begin at the lower-numbered end.
- [ ] Coordinates and matrices both work, and the temporary error for symmetric paths is gone.
- [ ] In every path mode, tests check moves and undo against a full recalculation, and the search passes the quality limit from section 11 against dynamic programming.
- [ ] Plain round trips are not slower than before: time per kick in fixed-kicks mode stays within measuring noise.
