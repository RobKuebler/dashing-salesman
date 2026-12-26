# 02: Search on after 4 edges

**Spec:** [spec.md](../spec.md). Reasons: [research on linkern and LKH](../research.md#linkern).

**Question:** Does the search find shorter tours if it continues where it now stops at 4 edges, alone or together with longer kick walks?

**What to build:** Only in `tsp-solver/prototype-core-search/`, about 100 lines. If no exchange of up to 4 edges gains at a city, keep the valid one with the largest partial gain and search on from it once, with full breadth, up to 7 or 8 edges. As now, nothing is written before the whole move is known to gain.

**Blocked by:** none

**Status:** ready-for-agent

- [ ] The new search passes the prototype's self-test, which checks every move against a full recalculation.
- [ ] `circuit.py` can make circuits on a regular grid, with most edges equally long, like pla85900.
- [ ] **First night,** pla33810, E100000.11 and C100000.11, 60 s, two seeds, from the flags of `proto-array` in `bench.py`. About 40 minutes:
  - as it is
  - `--steps 50`
  - `--tail 8`, the narrow chain the prototype already has
  - `--tail 8 --steps 50`
  - the new search
  - the new search with `--steps 50`
- [ ] The same night records excess and time after the first local search, before any kick, on E10000.11 and E100000.11. About 0.25% means the kicks are the weak point, 0.6% or more the descent.
- [ ] **Dropped for good** if no variant gains 0.1 points on pla33810.
- [ ] **Second night,** only if one does: at least five seeds on fresh generated instances (uniform, clustered, circuits on a grid) at 1, 10 and 60 s, and pla33810 again. Uniform and clustered may lose at most 0.02 points.
- [ ] The user decides whether it goes into the library.

## Comments

**2026-12-26, opened.** Moves of 5 edges were rejected twice (tickets 07 and 13 of the design). This is something else: the breadth stays small, and only the best dead end is continued. Two seeds cannot show a difference of 0.02 points, so the limit for uniform and clustered instances is only checked in the second night.
