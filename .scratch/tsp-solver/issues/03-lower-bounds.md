# Lower bounds without linear programming

Type: research
Status: resolved
Blocked by: none
Map: ../map.md

## Question

Which lower bound should branch and bound use, for symmetric and for asymmetric instances?

- Held-Karp 1-tree bound with subgradient ascent: typical gap, cost, branching rules, edge elimination, sizes proven in published work.
- Asymmetric: the assignment bound on the original matrix versus 1-trees on the converted instance (exact solve need not use conversion). How each behaves on nearly symmetric road-like costs.
- Can the bound also give a useful gap for large heuristic solves?
- Dynamic programming or other non-LP methods for tiny instances.

## Answer

Full findings with sources: branch `research/lower-bounds`, read with `git show research/lower-bounds:docs/research/lower-bounds.md`. Several original papers were only available as abstracts; such claims are marked there.

- **Symmetric:** Held-Karp 1-tree bound with subgradient ascent, plus deleting and forcing edges against the incumbent.
- **Branching matters as much as the bound:** on kroA100 one published 1-tree code timed out at 1,800 s while another with better branching took 52 s. Compare at least EnforceSparse, EnforceMaxRC and Shutler's rule.
- **Asymmetric:** 1-trees on the original matrix with separate in and out multipliers. The best bound equals the one on the converted instance, with n cities instead of 2n. So exact solve does not use conversion. Compute the assignment bound once at the root as well: exact on some strongly asymmetric instances, but 14-15% below Held-Karp on city-grid costs.
- **Gap for large heuristic solves:** possible, but valid only after a final 1-tree on the complete graph. Estimated seconds to tens of seconds at 100,000 cities; ticket 18 measured 0.7 to 0.9 s with the k-d tree. Even an optimal tour shows a gap of about 0.7%.
- **Tiny instances:** no separate solver; dynamic programming only as a test oracle. Superseded by ticket 16: `solve` uses dynamic programming up to 14 cities.
- **Expectation:** proofs routine to about 50 cities, likely at 100, luck beyond 150. On random planar instances with a 10 minute limit: 100% solved at 50 cities, 95.6% at 100.

Open: no published bound comparison on real road matrices; ticket 16 should measure one.
