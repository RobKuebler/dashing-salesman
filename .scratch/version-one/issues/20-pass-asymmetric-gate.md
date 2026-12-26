# 20: Pass the asymmetric gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Heuristic solve, asymmetric". Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md) and [27](../../tsp-solver/issues/27-asymmetric-gate.md).

**What to build:** The gate runner covers asymmetric instances, and `solve` passes.

**Blocked by:** 11, 19

**Status:** resolved

- [x] The gate runner runs the eight asymmetric instances at 1 and 10 s, and the prototype with `--mode mix` from the commit in section 11.
- [x] code253 and stilt1000.20 are included, as round trips and in the three path modes. The setup script generates stilt1000.20 with the command in section 11.
- [ ] A complete run passes both rules on one core. The results are committed, with the version, the machine and the date.
- [x] If settings had to be tuned, that was done on generated instances only, never on the benchmark instances, and all tests still pass.
- [x] If a rule cannot be met after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The rules are not relaxed without the user.
- [x] No other benchmark or build ran at the same time.

## Comments

**2026-12-24, gate runner.** `gate.py --part asymmetric` is built; without `--part` it runs after the coordinates and the lower bound. Nothing was measured: only the tests with made-up results and one trial on a tiny made-up matrix. Paths need ticket 19: until then their runs fail, and so does rule 2.

- **Rule 1,** the six instances: median excess at most 0.35% at 1 s and 0.10% at 10 s, and no worse than the prototype (ticket 11's 0.10 points or 25%, a miss repeated with ten new seeds). The limit is judged on the first five seeds and not repeated.
- **Rule 2,** code253 and stilt1000.20: no worse than the prototype only. code253's round trip is measured against its optimum, everything else here against the best of all runs.
- The prototype is `dc9f9aa` with `--mode mix --cand 8`, paths with `--path MODE --s 0 --e N-1`.

**Tonight,** one command, from the root of the main checkout once this is merged (it has `bench/work/`; in a checkout without it, setup downloads everything). Setup adds `inst/code253.mat` (from `realfiles.tar.gz`, already downloaded) and `inst/stilt1000.20.mat`, so it needs no new download. It also builds the rivals again.

```bash
bash .scratch/tsp-solver/bench/setup.sh && rm -rf dist && uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist && uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl --part asymmetric
```

**Duration,** from the budgets: 26 minutes of solver time, about 35 minutes with loading and the prototype's build. Each repeated miss adds up to 20 times its budget (20 s or 200 s). Setup's time was not measured.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `gate-asymmetric`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). **The gate does not pass** ([report](../results/2026-12-25-gate-asymmetric.md)). Rule 1 passes. Rule 2 fails on stilt1000.20 in three cases, each on repeat too. Nothing was tuned, as agreed with the user.

| Mode and time | New | Prototype | New, repeat | Prototype, repeat |
|---|---|---|---|---|
| Round trip, 1 s | 0.809 | 0.457 | 0.922 | 0.669 |
| Round trip, 10 s | 0.400 | 0.207 | 0.438 | 0.144 |
| Fixed start and end, 10 s | 0.410 | 0.276 | 0.514 | 0.384 |

**Cause not known.** With service times, ticket 27's comparison also got a little worse on small stilt instances. It was not checked whether ticket 27 changed which searches run on stilt1000.20: compare with `45719ec` there first.

**2026-12-25, evening: the version before ticket 27 compared** ([comparison](../results/2026-12-25-stilt-comparison.md)). On stilt1000.20, `main` (`97bdad5`) is worse than `45719ec` by 0.34% (tour, 1 s), 0.27% (tour, 10 s) and 0.22% (fixed start and end, 10 s), in 8 to 10 of 10 seeds. So the loss against the prototype comes mostly or wholly from changes after `45719ec`, which are ticket 27's. Which part of ticket 27 causes it, such as which searches now run, was not checked. The gate was run again on the same wheel ([report](../results/2026-12-25-evening-gate-asymmetric.md)): rule 1 passes, rule 2 fails.

**2026-12-25, cause found** ([measurement](../results/2026-12-25-stilt-cause.md)). The choice of searches is not it: `45719ec` and `97bdad5` both try both on stilt1000.20. The loss comes from the prices that ticket 27 adds to the matrix of the search with reversals (`add_prices` in `find_order_of`). With that call skipped, the current code is level with `45719ec` (+0.01, -0.01 and +0.00% in the three cases; with it, +0.18, +0.10 and +0.18%, a smaller loss than in the evening comparison). The call cannot simply go: ticket 27 needs it where each city has a large share of its own, such as service times. A fix would add the prices only there. Not tried, and whether rule 2 then passes is not known.

**2026-12-26, fixed** ([measurement](../results/2026-12-26-stilt-fix.md)). The prices now reach the search with reversals only where each city has a large cost of its own, such as a service time. stilt1000.20 is level with `45719ec` again, and ticket 27's gain with service times stays. **The gate still does not pass** ([report](../results/2026-12-26-gate-asymmetric-fix.md)): rule 2 fails in one case instead of three (round trip, 10 s: 0.343 against 0.215% on repeat). The remaining loss against the prototype is older than ticket 27, or noise on a busy machine; which was not checked.

**2026-12-26, final gate run: still not passed** ([report](../results/2026-12-26-gate-asymmetric-final.md), `0f337f6`, i5-10300H, load 1.1 at the start). Rule 1 passes. Rule 2 fails in one case, stilt1000.20 with fixed start and end at 10 s. The round trip at 10 s, the last miss before, passes on repeat.

| stilt1000.20, 10 s | New | Prototype | New, repeat | Prototype, repeat | Result |
|---|---|---|---|---|---|
| Round trip | 0.642 | 0.299 | 0.293 | 0.271 | passed on repeat |
| Fixed start and end | 0.286 | 0.112 | 0.233 | 0.093 | **failed** |
| Fixed start | 0.549 | 0.312 | 0.385 | 0.478 | passed on repeat |
| Free ends | 0.456 | 0.158 | 0.266 | 0.426 | passed on repeat |

**Suspected cause.** The new version's paths with fixed ends are 0.085% longer than the prototype's on average over the 15 seeds of this run. The rule allows about 0.10 points and judges a median of 5 or 10 runs, whose values swing by more than that, so each of the four cases can fail or pass from run to run (round trip at 10 s: 0.642 and 0.293 in one run). Where the 0.085% comes from is not known. What it is not:

- The prices: stilt1000.20 gets none for the search with reversals in all four modes, as before ticket 27 (checked on `0f337f6`).
- A deficit on this kind of instance: on generated stilt instances (seeds 101 to 104, 10 s, seeds 1 to 5) the prototype is level on round trips (ours +0.017 ± 0.080%) and behind on paths with fixed ends (ours -0.125 ± 0.077%).
- A setting of the search without reversals: ten single changes of temperature, kick size, candidates, breadth, kick places and trial time, none gained by more than its standard error ([measurement](../results/2026-12-26-stilt-settings.md)).

One known difference from the prototype was not tried: it picks 5 of the 8 candidates by how well they fit the 1-tree (alpha), we take the 8 cheapest. Design ticket 14 found no clear difference between the two.

**Tuning.** No setting was tuned. The rule for the prices was first chosen from runs on the benchmark's stilt1000.20; it was then checked on the generated instances, which lead to the same rule (prices everywhere: +0.112 ± 0.060%).

**For the user.** Passing needs either more search quality on stilt1000.20 that generated instances do not show the need for, or a rule with more room for this scatter. Rules were not changed.

**Stale elsewhere.** The README's asymmetric figures are from `97bdad5`: this run has rtilt1000.20 at 0.23% at 1 s (README: "at most 0.20%") and the stacker crane round trip at 0.70% at 1 s (README: 0.81%). The exact gate was not run again, although the search for its starting tour changed for asymmetric instances. Ticket 26 runs the whole gate on the final wheel.

**2026-12-26, closed by the user's decision.** The one failing case (stilt1000.20, fixed start and end, 10 s) is ignored for now and moved to [ticket 28](../../closing-the-gaps/issues/07-stilt-fixed-ends.md). The third box stays unchecked: the gate has not passed. The rule itself is unchanged.
