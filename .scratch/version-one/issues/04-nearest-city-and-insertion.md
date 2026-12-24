# 04: Nearest city, cheapest insertion and regret insertion

**Spec:** [section 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user can call `nearest_city`, `cheapest_insertion` and `regret_insertion` on any instance and gets the tour or path that the textbook rule gives.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] All three follow the rules in section 10 exactly, for symmetric and asymmetric instances in all endpoint modes, without a size limit.
- [ ] `initial_city` defaults to city 0 or the fixed start, `"all"` tries every city and keeps the best, and passing one with a fixed start raises `ValueError`.
- [ ] Insertion never goes before a fixed start or after a fixed end. At a free end, a city can be added outside for the cost of one edge.
- [ ] `cheapest_insertion` caches the cheapest outside city per tour edge.
- [ ] `regret_insertion` breaks ties and handles fewer than `k` positions as specified, and rejects `k` below 2.
- [ ] On symmetric round trips with whole-number costs, results match corrected copies of the user's notebook functions (linked in design ticket 12). Everything else is checked against a brute-force version of the rule on tiny instances.
- [ ] 1 to 4 cities, all special cases and Ctrl-C are tested.
