# 22: Compare paths with other solvers

**What to build:** Paths with fixed and with free ends, `solve` against the other solvers on the same instances and times.

**Blocked by:** 19

**Status:** ready-for-agent

- [ ] For each solver, either it takes paths itself or the instance is converted to a round trip. The conversion is checked on small instances against the optimum.
- [ ] Fixed and free ends, several sizes, uniform and clustered cities.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31, phase 1:** Harness written and reviewed: `paths.py`, `test_paths.py`. **Nothing has been run** (ticket 18 benchmark), only Python's syntax check.

- `solve` (fixed, free) and OR-Tools (fixed) take paths themselves. Everyone else gets an added city; LKH with fixed ends gets coordinates with a locked edge.
- Uniform and clustered, 200 / 1,000 / 5,000 cities (0.2 and 1 s; 1 and 10 s; 1, 10 and 60 s), 3 seeds, fixed and free ends. No start-only.
- linkern and LKH: four copies; fast-tsp, solve: four threads; OR-Tools once on one core, up to 1,000 cities. LKH on matrices gets the reading time on top.
- Not included: GA-EAX (reads only coordinates) and cuOpt (tickets 20, 21 choose their settings).
- Before measuring: rebase on `main` and take ticket 19's LKH choice (`LKH`, `lkh_settings` in `paths.py`; it runs four copies of 2.0.11 now).

Phase 2, from this folder. First the tests and a short smoke run (about 5 minutes), then the measurement (about 2 hours):

```bash
flock /home/robert/.cache/dashing-salesman-build.lock systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 bash -c 'W=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work; cargo build --release --manifest-path lib-run/Cargo.toml && PYTHONPATH=$W/venv/lib/python3.14/site-packages uv run --offline --no-project --python 3.14 --with pytest pytest -q test_paths.py'
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22-smoke.jsonl smoke
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22.jsonl
```

`paths.py run` takes the three locks itself, in the agreed order, and waits for them.
