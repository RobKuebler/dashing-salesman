# 22: Exact solve for asymmetric instances and paths

**Spec:** [section 8](../../tsp-solver/spec.md). Reasons: design tickets [08](../../tsp-solver/issues/08-exact-solve.md), [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** `solve_exact` works for every kind of instance and every endpoint mode.

**Blocked by:** 19, 21

**Status:** ready-for-agent

- [ ] The same branch and bound handles asymmetric instances on the original costs, without conversion, starting from the assignment's prices.
- [ ] Paths use a locked edge that is required from the start at cost 0, and a dummy city with cost 0 to all others. Neither appears in cost, bound or gap, nor in the tolerance for fractional costs.
- [ ] The start comes from the heuristic solve for that kind of instance and endpoint mode.
- [ ] Symmetric and asymmetric instances are told apart at compile time, so ticket 21's proofs do not get slower beyond measuring noise.
- [ ] Tests compare with dynamic programming for symmetric and asymmetric instances in all endpoint modes, and half of the cases start from a deliberately bad tour.
- [ ] 1 to 4 cities and all special cases from section 11 work in every mode. The temporary error from ticket 21 is gone.
