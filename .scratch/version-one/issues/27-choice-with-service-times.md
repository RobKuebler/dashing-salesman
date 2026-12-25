# 27: Service times must not decide which asymmetric search runs

**Spec:** [section 7](../../tsp-solver/spec.md), "Which one runs", which this ticket changes. Reasons: [ticket 18](18-asymmetric-with-reversals.md) and design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [25](../../tsp-solver/issues/25-asymmetric-pick.md).

**What to build:** `solve` finds equally good tours for an asymmetric instance with and without a service time per city. A service time adds the same to every tour, so it must not change which searches run.

**Blocked by:** 19. Better done before 20, because the asymmetric gate has to run again after this.

**Status:** resolved

**The problem:** `Choice::new` in `asymmetric.rs` tries both searches if the assignment bound is more than 7% below the 1-tree value. Service times raise both alike, so the share falls below 7%, and only the search without reversals runs. Clusters far apart trap that one in a wrong route between them. Measured in ticket 18 with 200 cities and 3,000 kicks:

| Cluster instances | More than 5% above the lower bound | Worst |
|---|---|---|
| Without service times, both searches tried | 0 of 200 | 1.95% |
| With random service times up to 10,000 or 100,000 per city, both never tried | 22 of 40 | 30.5% |

- [x] The difference between the two bounds is compared with something that service times do not change. First idea: `Guide::unit`, how much dearer the fifth candidate of a city typically is than the first.
- [x] The search with reversals gets the prices that are already calculated, added before both directions are averaged. Without them, large service times hide the distances from it.
- [x] A test adds service times to instances and checks that the choice stays the same, and that cluster tours stay within the limit of `comes_close_to_the_lower_bound`.
- [x] The new threshold is set on generated instances only, never on the benchmark instances. It is compared with the 7% rule on the kinds of instances from design tickets 20 and 25, and is not worse without service times.
- [x] C3000.11 as an asymmetric matrix is compared with and without a small service time. Design ticket 14 saw prices make its tours much worse (0.00 to 4.10% at 1 s). This also checks the prices that ticket 18 adds if one price per city makes the matrix symmetric.
- [x] If no threshold works well, both searches are always tried. That costs up to a fifth of the time where one was enough. The figures are noted under `## Comments`.
- [x] Section 7 of the spec describes the new rule.
- [x] Results on symmetric instances with fixed kicks stay the same.

The comparisons are benchmarks, so they need an idle machine.

## Comments

**2026-12-24, built.** The new rule also solves what ticket 19 found for paths between clusters. Two boxes stay open because they need benchmarks, see the end. The one about always trying both does not apply, because a threshold works, except with few connections.

**The rule:** both searches are tried if `(1-tree value - assignment bound) / cities` is more than 0.05 times `Guide::unit`. The search with reversals then gets the prices of the other one (`Ends::prices_before_merging` splits them up again if start and end are one city). Its temperature still goes by the mean edge, now with prices. `Guide::unit` was tried there and made a difference of at most 0.06% on average, better for clusters and worse for nearly symmetric costs.

**Exception: few connections.** If most cities have few, `Guide::unit` is the mean edge (ticket 17), and service times raise that. Nothing else at hand is free of them, so both searches are always tried then. The review found this: with the threshold alone, 2 of 5 nearly symmetric matrices of that kind with service times ended with a missing connection at 1e9, now none does. On random costs with few connections, tours were between 0.4% better and 0.4% worse with the same number of kicks (10 cases).

**Not covered:** if the unit is 0 because most arcs cost the same, a rounding margin in the bound can decide. That only costs time, because both are tried then.

**The threshold,** set on generated instances with 100 cities (the `KINDS` in `tests/asymmetric.rs`, 4 seeds, all endpoint modes, service times up to 0, 10,000 and 100,000):

| Kind | Difference by the new rule |
|---|---|
| Random costs, few connections (now always both) | at most 0.024 |
| Nearly symmetric, distances with a share per city | 0.137 to 0.260 |
| Clusters | 0.285 and more |

With 20, 50 and 200 cities (round trips and fixed ends, no service times), the first group stays below 0.07 and the others at 0.08 or more. With 20 cities both searches are therefore sometimes tried for random costs. The kinds from design tickets 20 and 25 were **not** looked at.

**Tours with the same number of kicks,** old rule against new, 100 cities and 1,000 kicks unless stated. Excess over the best tour of all runs in the same comparison, service times not counted:

| | Old, mean and worst | New, mean and worst |
|---|---|---|
| Paths between clusters, 5 instances | 1.9%, 9.0% | 0.01%, 0.04% |
| The same with service times up to 100,000 | 2.6%, 12.4% | 0.02%, 0.05% |
| Round trips in clusters, 200 cities, service times, 3 instances | 11.4%, 28.4% | 0.00%, 0.00% |
| The same without service times | 0.00%, 0.01% | 0.05%, 0.11% |
| Distances with a share per city, 12 instances | 0.00%, 0.00% | 0.00%, 0.00% |

- **A small loss without service times:** the fourth row. The rule tries both there as before, so it comes from the prices in the search with reversals. That is the point from design ticket 14, and why the comparisons below matter.
- **Free ends and a fixed start with a free end,** clusters and nearly symmetric costs with service times, 16 instances: where the old choice got trapped (4 cases), its paths cost 1 to 7% more, service times counted. Elsewhere the new one was at most 0.02% worse. With 6 to 14 cities, 3 of 720 missed the optimum.
- **Distances with a share per city now try both searches.** They lose up to a fifth of their kicks. The tours above were no worse, but at 1,000 cities and more, that is not known. It could also hit disk1000.20, shop1000.20 and super1000.20 in the gate of ticket 20.
- **Without prices,** the search with reversals alone made nearly symmetric tours 68% too long on average with service times up to 100,000.

**Checked:** 732 results on symmetric instances and on matrices that one price per city makes symmetric, in all endpoint modes, are the same as at `45719ec` to the last bit. Only `asymmetric.rs` changed outside the tests.

**To measure on an idle machine.** `service_times.py` compares two versions with and without service times. From the root of the repository, with the instances in `.scratch/tsp-solver/bench/work/`, first the two wheels:

```bash
git worktree add --detach ../t27-before 45719ec
```

```bash
(cd ../t27-before && uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out "$OLDPWD/dist/before") && uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist/after
```

**1. The kinds from design tickets 20 and 25** (750 instances with 15 to 60 cities, 60 with 80 and 100). About 25 minutes:

```bash
for v in before after; do taskset -c 2 uv run --isolated --no-project --with numpy --with dist/$v/*.whl python .scratch/tsp-solver/bench/service_times.py run dist/kinds.jsonl $v --budget 0.2 --service 100000 .scratch/tsp-solver/bench/work/t20/{small,mid}/*.mat; done; python3 .scratch/tsp-solver/bench/service_times.py report dist/kinds.jsonl
```

In the rows with service times up to 0, "after" must not be worse than "before" (design ticket 20 had a mean of 0.01% and 3% above the optimum). In the rows with 100000, "after" should be as good as without service times.

**2. C3000.11,** only as a check, never for tuning. About 10 minutes:

```bash
for v in before after; do for s in 1 10; do taskset -c 2 uv run --isolated --no-project --with numpy --with dist/$v/*.whl python .scratch/tsp-solver/bench/service_times.py run dist/c3000.jsonl $v --budget $s --seeds 5 .scratch/tsp-solver/bench/work/tune/C3000.11.tsp; done; done; python3 .scratch/tsp-solver/bench/service_times.py report dist/c3000.jsonl
```

- "symmetric" with service times up to 1000 against 0: whether ticket 18's prices from the assignment problem hurt. "Before" and "after" do the same there.
- "uneven": whether the prices of the 1-tree hurt the search with reversals. If "after" is clearly worse than "before" in the row with 0, prices should only be added where the shares per city are large.

Afterwards, `git worktree remove ../t27-before`. The gate of ticket 20 has to run again too.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). **Merged into `main`,** because the comparisons meet the boxes. The kinds of design tickets 20 and 25, 1,620 runs per row, 0.2 s each:

| Service times | Old rule: mean, worst, above 1% | New rule |
|---|---|---|
| none | 0.005%, 0.86%, 0 | 0.005%, 1.08%, 1 |
| up to 100,000 | 0.025%, 2.42%, 13 | 0.007%, 1.56%, 3 |

**Two small losses:** without service times, one crane run ends above 1% (worst 0.86 → 1.08%). With service times, the stilt instances are worse (mean 0.01 → 0.04%, worst 0.86 → 1.56%, runs above 1% 0 → 2 of 108). The gate of ticket 20 fails on stilt1000.20; whether this change plays a part there is not checked.

C3000.11 as a matrix, mean excess of five runs: where the costs are uneven, the new rule is better at 1 s (0 and 1000: 1.89 and 2.46 → 1.19 and 1.24%) and about level or better at 10 s (0.17 and 0.20 → 0.23 and 0.01%). Where it is symmetric, both versions are alike; a service time costs some quality at 1 s (0.42 → 0.67%) and none at 10 s. Always trying both searches is therefore not needed.
