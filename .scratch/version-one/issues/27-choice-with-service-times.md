# 27: Service times must not decide which asymmetric search runs

**Spec:** [section 7](../../tsp-solver/spec.md), "Which one runs", which this ticket changes. Reasons: [ticket 18](18-asymmetric-with-reversals.md) and design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [25](../../tsp-solver/issues/25-asymmetric-pick.md).

**What to build:** `solve` finds equally good tours for an asymmetric instance with and without a service time per city. A service time adds the same to every tour, so it must not change which searches run.

**Blocked by:** 19. Better done before 20, because the asymmetric gate has to run again after this.

**Status:** ready-for-agent

**The problem:** `Choice::new` in `asymmetric.rs` tries both searches if the assignment bound is more than 7% below the 1-tree value. Service times raise both alike, so the share falls below 7%, and only the search without reversals runs. Clusters far apart trap that one in a wrong route between them. Measured in ticket 18 with 200 cities and 3,000 kicks:

| Cluster instances | More than 5% above the lower bound | Worst |
|---|---|---|
| Without service times, both searches tried | 0 of 200 | 1.95% |
| With random service times up to 10,000 or 100,000 per city, both never tried | 22 of 40 | 30.5% |

- [ ] The difference between the two bounds is compared with something that service times do not change. First idea: `Guide::unit`, how much dearer the fifth candidate of a city typically is than the first.
- [ ] The search with reversals gets the prices that are already calculated, added before both directions are averaged. Without them, large service times hide the distances from it.
- [ ] A test adds service times to instances and checks that the choice stays the same, and that cluster tours stay within the limit of `comes_close_to_the_lower_bound`.
- [ ] The new threshold is set on generated instances only, never on the benchmark instances. It is compared with the 7% rule on the kinds of instances from design tickets 20 and 25, and is not worse without service times.
- [ ] C3000.11 as an asymmetric matrix is compared with and without a small service time. Design ticket 14 saw prices make its tours much worse (0.00 to 4.10% at 1 s). This also checks the prices that ticket 18 adds if one price per city makes the matrix symmetric.
- [ ] If no threshold works well, both searches are always tried. That costs up to a fifth of the time where one was enough. The figures are noted under `## Comments`.
- [ ] Section 7 of the spec describes the new rule.
- [ ] Results on symmetric instances with fixed kicks stay the same.

The comparisons are benchmarks, so they need an idle machine.
