# 05: Swap and 2-opt

**Spec:** [section 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user passes an order to `swap` or `two_opt` and gets back an improved one that no further swap or reversal can improve.

**Blocked by:** 03

**Status:** ready-for-agent

- [ ] Both work on symmetric and asymmetric instances in all endpoint modes, without a size or step limit.
- [ ] `move="best"` takes the best move per step, `"first"` the first improving one. Every possible move is checked, including those the user's notebooks skip.
- [ ] A move counts only if it gains more than the tolerance in section 4, so both methods always end.
- [ ] Fixed cities never move, and `two_opt` can also reverse everything up to a free end.
- [ ] On asymmetric round trips, `two_opt` checks reversing a stretch and reversing the rest.
- [ ] An `order` that does not fit the instance or its endpoint mode raises an error that names the problem.
- [ ] On symmetric round trips with whole-number costs, results match corrected copies of the user's notebook functions. Everything else is checked by brute force on tiny instances: no improving move is left at the end.
- [ ] 1 to 4 cities, all special cases and Ctrl-C are tested.
