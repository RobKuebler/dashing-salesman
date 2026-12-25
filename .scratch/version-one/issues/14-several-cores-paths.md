# 14: Several cores for paths

**Spec:** [section 6](../../tsp-solver/spec.md) and [section 11](../../tsp-solver/spec.md), "Several cores". The user added paths on 2026-12-24, see the comments in design ticket [24](../../tsp-solver/issues/24-assemble-spec.md).

**What to build:** `solve` also uses several cores for paths given as coordinates with at least 10,000 cities. The release check for several cores exists and passes. Paths were never built in parallel, not even in the prototype.

**Blocked by:** 11, 13

**Status:** resolved

- [x] All three path modes run on several threads. Suggested: cut only the real path and leave the dummy city and the locked edge out of all pieces.
- [x] The result is always a valid path with the right ends and cost, and a fixed number of kicks and threads gives the same result twice.
- [x] The gate runner has the check for several cores: E100k.0 and pla85900, 10 s, three seeds, and the median cost with 4 threads lower than with 1, for round trips and each path mode.
- [x] Round trips pass the check.
- [x] Every path mode passes too. If one does not after a serious attempt, all paths use one core in version one, as section 13 allows, and the numbers are noted under `## Comments`.

## Comments

**2026-12-24, built, but not measured.** Paths given as coordinates with at least 10,000 cities now use several threads, as round trips do. The two open boxes need the measurement below.

**How it works.** Before each cut, the round trip behind the path is turned so that it begins at one end of the path. The dummy city or the locked edge then lies at the seam, and only the real path is cut. The thread that searches the whole tour gets the dummy city back.

**Decided here:**

- **The cuts move by up to half a piece** in either direction, all by the same random amount, because the first piece has to begin at the end of the path. So the first and last piece hold between 0.5 and 1.5 times as many cities as the others. A path therefore needs 20 cities per thread instead of 10, and `solve` never goes below 1,000.
- **The ends of the path** only change in the last quarter of each round, as section 6 of the spec says.
- **The locked edge does not count in the mean edge** that all pieces measure in.

**To switch paths off again,** add `|| self.endpoints != EndpointMode::RoundTrip` to the condition in `Instance::threads` in `solve.rs`. Nothing else in the solver has to change. What describes or checks it does: the comment on `solve` there and in `dashing-salesman-python/src/lib.rs`, the test `only_large_instances_with_coordinates_use_several_threads`, and `cores_cells` in `gate.py`, which should then leave out the path modes, with the two tests in `test_gate.py` that name them.

**What stayed the same.** With a fixed number of kicks, the orders are those of `e61a027`: round trips on 1, 3 and 7 threads and paths on one, with 300, 2,000 and 10,000 cities, in all three metrics at 10,000, and 6,000 small instances of every kind on one thread.

**Do the threads help? A first look, counted in kicks.** 3 threads with 300 kicks each, against one thread with 300. Generated instances with 1,500 cities, 6 each, one seed, in % of the cost:

| | Uniform | Clustered |
|---|---|---|
| Round trip | -0.11 | -0.08 |
| Fixed start and end | -0.02 | -0.03 |
| Fixed start | -0.08 | +0.02 |
| Both ends free | -0.05 | -0.22 |

Single runs differ by up to 0.5% in either direction, so this shows no weak mode, but it proves no gain either. At 10,000 cities, 2,000 kicks and one seed, 3 threads were better for round trips and both modes with a fixed start, and 0.02% worse with free ends. That is why the tests only check that large paths are valid, not that they get better.

**The gate's check** is a part of its own in [gate.py](../../tsp-solver/bench/gate.py), with one verdict per mode. Without `--part`, the gate runs it too. Its runs are not tied to one core, also those with one thread, so that both sides run under the same conditions. A run without a valid tour fails its mode. Runs that take longer than their budget only cause a warning.

**The measurement,** one command, alone on the machine, from the root of the main checkout:

```bash
rm -rf dist && uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist && uv run --no-project --python 3.14 --with numpy .scratch/tsp-solver/bench/gate.py --wheel dist/dashing_salesman-*.whl --part several-cores
```

2 instances x 4 modes x 3 seeds x 2 thread counts x 10 s = 8 minutes of solving. With loading and checking, about 10 to 12 minutes, plus building the wheel. `--short` tries every step on E10k.0 at 1 s in about a minute. From a checkout without `bench/work/`, add `--data FOLDER`. The machine needs at least 4 physical cores.

**2026-12-25, part of the night run.** [night.py](../../tsp-solver/bench/night.py) measures this with all other open tickets: `gate-several-cores`. The version under test is `97bdad5`, `main` with ticket 27. Not measured yet.

**2026-12-25, measured** on `97bdad5` (i5-10300H, night run, [summary](../results/2026-12-25-night-run.md)). The gate for several cores passes ([report](../results/2026-12-25-gate-several-cores.md)). 4 threads against 1 on E100k.0 and pla85900 at 10 s: median cost 0.11 to 0.25% lower in all eight cases. Paths keep several cores.
