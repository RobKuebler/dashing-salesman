# 03: Create instances and solve up to 14 cities

**Spec:** [sections 3 and 4](../../tsp-solver/spec.md). Reasons: design tickets [05](../../tsp-solver/issues/05-distances.md), [10](../../tsp-solver/issues/10-python-api.md) and [16](../../tsp-solver/issues/16-exact-speed.md).

**What to build:** A user creates an `Instance` from coordinates or a matrix, in any endpoint mode, and gets the optimal order and its cost from `solve` for up to 14 cities. Wrong input is rejected with a message that names the exact problem. Rust offers the same `Instance` and methods, with errors as `Result`.

**Blocked by:** 01

**Status:** ready-for-agent

- [ ] `from_coordinates` and `from_matrix` work as in section 3, with the three metrics, copied `f64` input and `inst.symmetric`.
- [ ] Every rejected input listed under "Errors" raises `ValueError` or `TypeError` and names the problem, including the workaround for `end` without `start`. The `initial_city` and `order` checks come with tickets 04 and 05.
- [ ] Dynamic programming returns the best order, not only its cost, for symmetric and asymmetric instances in all four endpoint modes. `solve` returns within about 10 ms.
- [ ] Results follow the promised order, and `cost` is recalculated from the final order and the original costs.
- [ ] 1 city gives `[0]` at cost 0, and a round trip of 2 cities counts both costs.
- [ ] `solve` requires `time_budget` and accepts `seed` and `threads`. Ctrl-C works as in ticket 01.
- [ ] From 15 cities on, `solve` raises a clear temporary error. Tickets 07, 10, 17 and 19 remove it case by case.
- [ ] Tests compare with brute force on tiny instances of every kind. They use fixed seeds, and one setting raises the number of instances for the long run before a release. Later tickets reuse this setup.
- [ ] Tests cover all cities in one place, duplicates, cities on a line, ties and missing connections at 1e9.
