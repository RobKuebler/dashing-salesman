# 23: Pass the exact gate

**Spec:** [section 11](../../tsp-solver/spec.md), "Exact solve". Reasons: design tickets [16](../../tsp-solver/issues/16-exact-speed.md) and [20](../../tsp-solver/issues/20-asymmetric-gaps.md).

**What to build:** The gate runner covers the exact solve, and `solve_exact` passes on the 143 instances.

**Blocked by:** 02, 11, 22

**Status:** resolved

- [x] The gate runner runs all 143 instances from ticket 02 with 10 s each, including the start, and compares with the reference costs.
- [x] No proof is wrong, and no bound is above a known optimum.
- [x] Each group in the table in section 11 reaches its minimum number of proofs.
- [x] The results are committed, with the version, the machine and the date.
- [x] If a group misses its minimum after a serious attempt, the ticket stays open, with the numbers and the suspected cause under `## Comments`. The minimum is not lowered without the user.
- [x] How far the exact solve's goals in section 11 are met is noted. They do not block this ticket.
- [x] No other benchmark or build ran at the same time.

## Comments

**2026-12-24, gate runner.** `gate.py --part exact` is built; without `--part` it runs after the other parts. Nothing was measured. Asymmetric instances fail until ticket 22 is merged, so their three groups cannot pass before that.

- **One run per instance** of the 143, 10 s including the start, one pinned core, each in its own process. References are those of `exact.tsv`, instances are checked against `EXACT.sha256`.
- **Rule 1,** nothing wrong: no run without a valid tour, the reported cost is that of the tour, no bound above the reference or above the own tour, no proof of a tour dearer than the reference, no tour below a known optimum. E200.4 and C200.4 have no optimum: a cheaper proof there is allowed, a bound above the reference is not.
- **Rules 2 to 6,** the five groups of section 11. A proof counts only if it came within 10 s and nothing in that run is wrong. A group with an instance missing is `NOT EVALUATED`.
- **Goals,** not judged: pr76, kroB150, kroA200 and the 34 asymmetric instances with 100 to 200 cities. Those not proven at 10 s run again with 60 s. A wrong claim there fails rule 1 as well.
- Section 11 names no rival or prototype for the exact solve, so none is run.

**Tonight,** from the root of the main checkout once this is merged. `setup.sh` needs no new download if the 40 TSPLIB files that ticket 16 saved are copied to where it looks for them; all 40 match `SHA256SUMS`. It writes `work/exact/`, which the main checkout does not have yet, and builds the rivals again.

```bash
cp -n .scratch/tsp-solver/bench/work/t16/tsplib/*.tsp.gz .scratch/tsp-solver/bench/work/dl/
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 bash .scratch/tsp-solver/bench/setup.sh
```

```bash
rm -rf dist && systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl --part exact
```

The 3 GB limit is for the machine's sake. The gate does not check that a solve stays below the 1.5 GB of spec section 8 (ticket 16 measured with that limit).

The report is the `.md` in `.scratch/tsp-solver/bench/gate-work/results/` (Git-ignored): copy it here, then commit.

**Duration,** from the budgets: at most 24 minutes for the 143 runs (a proof ends a run early) plus at most 37 minutes for the goals, so about 30 to 60 minutes. Setup and the wheel were not timed.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `gate-exact`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). **The gate passes** ([report](../results/2026-12-25-gate-exact.md)). No wrong proof. Proven: symmetric 54 of 55 and 18 of 19, asymmetric 11 of 13, 22 of 26 and 6 of 6. **Goals:** 30 of 37 proven within 60 s. Open: kroA200, stilt100.1, dc126, dc176, dc188, ftv160, ftv170.
