# 04: Nearest city, cheapest insertion and regret insertion

**Spec:** [section 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user can call `nearest_city`, `cheapest_insertion` and `regret_insertion` on any instance and gets the tour or path that the textbook rule gives.

**Blocked by:** 03

**Status:** resolved

- [x] All three follow the rules in section 10 exactly, for symmetric and asymmetric instances in all endpoint modes, without a size limit.
- [x] `initial_city` defaults to city 0 or the fixed start, `"all"` tries every city and keeps the best, and passing one with a fixed start raises `ValueError`.
- [x] Insertion never goes before a fixed start or after a fixed end. At a free end, a city can be added outside for the cost of one edge.
- [x] `cheapest_insertion` caches the cheapest outside city per tour edge.
- [x] `regret_insertion` breaks ties and handles fewer than `k` positions as specified, and rejects `k` below 2.
- [x] On symmetric round trips with whole-number costs, results match corrected copies of the user's notebook functions (linked in design ticket 12). Everything else is checked against a brute-force version of the rule on tiny instances.
- [x] 1 to 4 cities, all special cases and Ctrl-C are tested.

## Comments

**Decisions the spec leaves open**

- **Rust** takes `initial_city` as an enum, `InitialCity` (`First`, `City`, `All`).
- **Ties:** nearest city and cheapest insertion take the lowest city number. Both insertion methods take the first position along the trip, counted from the initial city. With `"all"`, the lowest initial city wins.
- **`k` above the number of cities** never has enough positions, so it runs cheapest insertion.
- **Ctrl-C** is tested with `nearest_city(initial_city="all")` on 20,000 cities. `_wait_for_ctrl_c` is gone.

**2026-12-24, build times.** Uniform cities, release build on the laptop, one core, nothing else running. The two insertion methods ran only once at 10,000 cities:

| Method | 1,000 cities | 10,000 cities |
|---|---|---|
| `nearest_city` | 0.001 s | 0.086 s |
| `cheapest_insertion` | 0.023 s | 2.9 s |
| `regret_insertion` | 0.023 s | 2.5 s |
