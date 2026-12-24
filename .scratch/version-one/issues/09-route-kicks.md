# 09: Route kicks

**Spec:** [section 5](../../tsp-solver/spec.md), step 5. Reasons: design ticket [15](../../tsp-solver/issues/15-clustered-trap.md).

**What to build:** `solve` gets out of wrong routes between clusters, so clustered instances given as coordinates end much closer to the best known tour.

**Blocked by:** 07

**Status:** ready-for-agent

- [ ] Route kicks pick a long edge and 1 to 3 of the 8 long edges closest to it, and reconnect them in the cheapest of 4 random ways. "Long" is defined as in section 5.
- [ ] They get at most 60% of the time, and a local kick always follows.
- [ ] The list of long edges is kept up to date instead of being rescanned. A test compares it with a full rescan, also after an undo.
- [ ] They run only for coordinates.
- [ ] In fixed-kicks mode the number of route kicks is fixed too, so results stay repeatable.
- [ ] Every route kick and its undo is checked against a full recalculation.
- [ ] On generated clustered instances of about 10,000 cities, the median excess is lower than without route kicks, and uniform instances do not get noticeably worse. The numbers are noted under `## Comments`.
