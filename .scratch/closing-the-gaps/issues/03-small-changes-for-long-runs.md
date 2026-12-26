# 03: Small changes for long runs

**Spec:** [spec.md](../spec.md). Reasons: [research on newer heuristics](../research.md#newer-heuristics) and [fast-tsp](../research.md#fast-tsp).

**Question:** Which of three small changes shorten the tours at 10 and 60 s?

**What to build:** Each one behind a flag in `tsp-solver/prototype-core-search/`, measured alone, then the useful ones together.

1. **More candidates when there is time:** 12 per city instead of 8 if the budget is above about 1 ms per city. Ticket 12 of version one measured about 0.1 points gained at 10 s and as much lost at 1 s, but never made it depend on the budget.
2. **Slower cooling at the end:** the temperature falls geometrically to 1% of its start, or to another low end, instead of linearly to 0. About 3 lines.
3. **A looser gain rule:** one step of a move may have no gain if the step before had one. About 5 lines.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] Measured on fresh generated instances (uniform, clustered, circuits from tickets 01 and 02) with 3,000 to 100,000 cities, at 1, 10 and 60 s, five seeds.
- [ ] Each change is dropped if it gains less than 0.02 points in the median at 10 and 60 s, or costs uniform or clustered instances more than 0.02 at any budget.
- [ ] The user decides what goes into the library. More than 8 candidates changes section 5 of the version-one spec.

## Comments

**2026-12-26, opened.** Waits for ticket 01, because a changed share of route kicks changes what these are compared with.
