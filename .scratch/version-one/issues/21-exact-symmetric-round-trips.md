# 21: Exact solve for symmetric round trips

**Spec:** [section 8](../../tsp-solver/spec.md). Reasons: design tickets [05](../../tsp-solver/issues/05-distances.md), [08](../../tsp-solver/issues/08-exact-solve.md) and [16](../../tsp-solver/issues/16-exact-speed.md).

**What to build:** `solve_exact` finds a round trip on a symmetric instance and proves it optimal. If the budget runs out first, it returns the best tour, a lower bound and the gap. Write the branch and bound so that ticket 22 can add asymmetric instances and paths to the same code.

**Blocked by:** 16

**Status:** resolved

- [x] The result has `order`, `cost`, `lower_bound`, `gap_percent` and `proven_optimal`, with the gap rules in section 3 for a bound of 0.
- [x] The solve follows section 8: heuristic start, root with a check of all pairs, patient ascent on the short list, excluding and requiring edges, branching by trial, and restarts.
- [x] Coordinates never become a matrix. The root uses the k-d tree check, a combination the prototypes never tried.
- [x] Both meanings of proven optimal work, and the solver detects which one applies. The rounding margin is subtracted from every bound.
- [x] `time_budget=None` runs until the proof, or stops after the root if too many edges remain. Memory stays below 1.5 GB.
- [x] The root reserves time for one check of all pairs, so a short budget still gives a valid lower bound.
- [x] Tests compare with dynamic programming, and half of the cases start from a deliberately bad tour. No proof is wrong and no bound is above the optimum.
- [x] Asymmetric instances and paths raise a clear temporary error until ticket 22. Ctrl-C works.
- [x] A few symmetric instances of about 100 cities are proven within 10 s. Names and times are noted under `## Comments`.

## Comments

**2026-12-24, built.** Two boxes are open because no measurements were possible yet, see the end. Everything else in them is built.

**Where things are,** all in `dashing-salesman/src/`:

- `exact_solve.rs`: `Instance::solve_exact` and its result `ExactTrip`, the gap rules and the temporary errors.
- `branch_and_bound.rs`: the root, restarts, open parts, trials and the price ascent.
- `one_tree.rs`: the 1-tree, its bound, and which edges to exclude and require.
- `lower_bound.rs`, `matrix_lower_bound.rs`, `kd_tree.rs`: `Check::prove` is what `lower_bound()` did before, now with a clock. `Check::cheap_edges` finds every edge below a limit exactly once, through the k-d tree or row by row.

**Decisions**

- **Start:** 25 ms below 100 cities, then 2 ms per city, but at most half of the budget. Up to 14 cities it comes from dynamic programming, as in `solve`.
- **Short budgets:** the first check of all pairs always runs, without prices. The price rounds stop as soon as only the time that one took is left, so that their own check still fits.
- **Too many edges:** the solve stops after the root if edges left times cities is above 125 million. An open part takes 4 bytes per edge and holds no prices, and there are never more of them than cities. So they take at most 500 MB together. At 1,000 cities, that allows 125 edges per city.
- **Proven with fractional costs:** `lower_bound` is then usually the cost minus one billionth, so the gap is about 1e-7% and not 0.
- **Excluding an edge** uses a larger margin than the prototype: 64 (n + 1) x machine epsilon x (the difference still missing + the replaced edge with prices). The prototype's fixed factor of 8 did not cover long tours with missing connections. The reasoning is in the code.
- If the first tour costs 2^53 or more and a later one less, the solve starts over, so that whole-number costs still get the stronger proof.

**Checked:** the same optimum as dynamic programming for all kinds of symmetric instances up to 9 cities and with 13, from a very bad tour and from an optimal one, and stopped after 0, 1 and 4 parts. That includes ties, missing connections at 1e9 and 1e16, costs of very different sizes, beyond 2^53 and as large as allowed. Excluding and requiring were also compared with every possible tour, with random prices. Of eleven bugs planted by hand, all nine that could make a proof wrong were caught, and the other two only made the search look at more than it has to. A debug build proves the reference costs of berlin52, eil51 and M50.3.

**Known limit:** if costs are so large that rounding errors exceed the differences between tours, for example 1e15 plus 0, 1 or 2, only trying all tours is a proof. That takes very long from about 9 cities on.

**To measure on an idle machine.** The wheel first:

```bash
uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

Instances of about 100 cities, 10 s each at most. The script also compares with the reference costs. The files come from `setup.sh`:

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/exact_time_and_memory.py .scratch/tsp-solver/bench/work/exact/{kroA100,kroB100,rd100,E100.3,C100.3}.tsp .scratch/tsp-solver/bench/work/exact/M100.3.mat
```

Memory without a time budget, on instances that should stop after the root. This takes about 3 GB of free memory if something is wrong, and the limit is 1.5 GB:

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/exact_time_and_memory.py --budget 0 .scratch/tsp-solver/bench/work/inst/{E10k.0,C10k.0}.tsp
```

Memory with many open parts, for 60 s:

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/exact_time_and_memory.py --budget 60 .scratch/tsp-solver/bench/work/exact/{pr76,kroA200,C200.4}.tsp
```

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `exact-without-budget` and `exact-many-parts`, and the instances of about 100 cities are part of `gate-exact`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). Without a time budget, E10k.0 and C10k.0 stop after the root after 20.5 s and peak at 43 MB. With 60 s, pr76, kroA200 and C200.4 peak at 35 MB. kroA100, kroB100, rd100, E100.3, C100.3 and M100.3 are each proven within 0.7 s.
