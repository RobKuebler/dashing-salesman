# 11: Gate runner for coordinates

**Spec:** [section 11](../../tsp-solver/spec.md), "Release gate" and "Work on the benchmark scripts". Reasons: design tickets [01](../../tsp-solver/issues/01-rivals.md) and [11](../../tsp-solver/issues/11-speed-targets.md).

**What to build:** One command measures an installed wheel against the prototype and the rivals on the coordinate instances, applies the rules of the gate, and says for each rule whether it passed. The existing benchmark script is the starting point. Tickets 14, 15, 20 and 23 add their own checks to it.

**Blocked by:** 07

**Status:** resolved

- [x] The version under test is a wheel, installed in a clean environment, not a local build.
- [x] Runs are fresh instead of skipped when `results.jsonl` already has them. Five seeds, `threads=1`, and the instances and budgets from section 11.
- [x] The prototype is built from the commits listed in section 11, and the script fails clearly if one no longer builds.
- [x] Rules 1, 2 and 3 are evaluated automatically, with their exemptions, and rule 4 repeats a miss once with ten new seeds for both sides.
- [x] Path modes can be run for the version under test and for the prototype. Until ticket 10 is done, they are reported as not available instead of failing the script.
- [x] Only one benchmark runs at a time: a second start refuses to run while the first is going.
- [x] A short mode with one small instance and one short budget runs through every step in a few minutes. Its output is noted under `## Comments`.
- [x] Instances and rivals are downloaded by the setup script, never committed.

## Comments

**The runner** is [gate.py](../../tsp-solver/bench/gate.py). `bench.py` and its old results are unchanged. All commands run from the repository's root.

The short mode:

```bash
uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

```bash
uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl --short
```

The full gate is the second command without `--short`. `dist/` must hold one wheel only. From a checkout without `bench/work/`, add `--data FOLDER`; nothing is written there. Results land in `bench/gate-work/results/` (Git-ignored): a `.jsonl` with every run as it finishes, and a `.md` with the verdicts.

Tests of the rules, scorer and lock, without running a solver:

```bash
uv run --no-project --with numpy --with pytest pytest .scratch/tsp-solver/bench/test_gate.py
```

**Duration of the full gate**, from runs and budgets: 3.8 hours of solver time (3.7 while the package has no paths), plus building, loading and repeats. A repeated miss against one reference adds 20 times its budget, so up to 20 minutes at 60 s.

**What it does beyond the rules:**

- A run of the new version without a valid tour fails its rule, with no repeat. A missing or failed run of a reference leaves the rule `NOT EVALUATED`. The gate passes only if rules 1 to 3 all say `PASSED`.
- It warns, without failing, if the new version takes longer than its budget. No rule covers that.
- Every solver gets copies of the instances, checked against `INSTANCES.sha256`.

**Not covered:** LKH is not run, so it does not say how far the goals are met (ticket 12 asks for that). The check for a busy machine runs once, at the start; later only the load average of each run is recorded.

**2026-12-24, short mode,** run alone at `50497ce`, about two minutes. It went through every step, the repeat included. Chrome used a quarter of a core at the start, which the script reported.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pcb3038 | tour | 1 s | proto | 0.309 | 0.224 | 0.329 | 0.242 | passed |
| 2 | pcb3038 | tour | 1 s | linkern | 0.309 | 0.272 | 0.329 | - | passed |
| 2 | pcb3038 | tour | 1 s | fast-tsp | 0.309 | 0.250 | 0.329 | - | passed |
| 3 | pcb3038 | fixed | 1 s | proto | - | - | - | - | not available |
| 3 | pcb3038 | start | 1 s | proto | - | - | - | - | not available |
| 3 | pcb3038 | free | 1 s | proto | - | - | - | - | not available |

Rules 1 and 2 passed and rule 3 was not available. This is a trial of the script, not a gate result.
