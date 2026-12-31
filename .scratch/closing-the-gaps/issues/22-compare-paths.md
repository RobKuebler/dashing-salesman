# 22: Compare paths with other solvers

**What to build:** Paths with fixed and with free ends, `solve` against the other solvers on the same instances and times.

**Blocked by:** 19

**Status:** ready-for-agent

- [ ] For each solver, either it takes paths itself or the instance is converted to a round trip. The conversion is checked on small instances against the optimum.
- [ ] Fixed and free ends, several sizes, uniform and clustered cities.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31, phase 1:** Harness written and reviewed: `paths.py`, `test_paths.py`. Verified the same day under the build lock: the 20 tests pass, the conversion tests fail if the conversion is broken on purpose, and a smoke run (200 cities, 0.2 s, 44 runs) gave a path in every run. Runs with 1,000 and 5,000 cities have never been tried.

- `solve` (fixed, free) and OR-Tools (fixed) take paths themselves. Everyone else gets an added city; LKH with fixed ends gets coordinates with a locked edge.
- Uniform and clustered, 200 / 1,000 / 5,000 cities (0.2 and 1 s; 1 and 10 s; 1, 10 and 60 s), 3 seeds, fixed and free ends. No start-only.
- linkern and LKH: four copies; fast-tsp, solve: four threads; OR-Tools once on one core. Nobody gets extra time: a solver without a path in time is `no path` in the table.
- GA-EAX and cuOpt too (added the same day at the user's request). GA-EAX's copy gets a matrix reader and runs with all four settings of ticket 20, the report takes the best; its clock includes reading the matrix. cuOpt as in ticket 21.
- Known minor handicap: with free ends and over 500 cities, the added city overflows one of GA-EAX's neighbor lists, which only skips some cities in its first 2-opt.
- **Needs `eax_compare.py` (ticket 20) and `cuopt_compare.py` (ticket 21) in this folder**, from `main` or from their branches.
- Before measuring: rebase on `main` and take ticket 19's LKH choice (`LKH`, `lkh_settings` in `paths.py`; it runs four copies of 2.0.11 now).

Phase 2, from this folder, after rebasing on `main`. The user agreed on 2026-12-31 (also in the coordinator chat) to stopping voxtype, and later the same day to keeping it off until all benchmarks are done: `paths.py run` stops it, nobody here starts it (the coordinator does).

Build, then the tests and a short smoke run (about 10 minutes), then the measurement (about 4 hours, estimated from the time limits):

```bash
flock /home/robert/.cache/dashing-salesman-build.lock systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 cargo build --release --manifest-path lib-run/Cargo.toml
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py prepare
```

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 bash -c 'systemctl --user stop voxtype; PYTHONPATH=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/lib/python3.14/site-packages uv run --offline --no-project --python 3.14 --with pytest pytest -q -p no:cacheprovider test_paths.py'
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22-smoke.jsonl smoke
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22.jsonl
```

`paths.py prepare` and `run` take the three locks themselves, in the agreed order, and wait for them.
