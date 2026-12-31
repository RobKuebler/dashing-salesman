# 22: Compare paths with other solvers

**What to build:** Paths with fixed and with free ends, `solve` against the other solvers on the same instances and times.

**Blocked by:** 19

**Status:** resolved

- [x] For each solver, either it takes paths itself or the instance is converted to a round trip. The conversion is checked on small instances against the optimum.
- [x] Fixed and free ends, several sizes, uniform and clustered cities.
- [x] Measured at night, one benchmark at a time, every command with a memory limit.

## Answer

[Results](../results/2026-12-31-paths.md): on 28 cells (two modes, two kinds, three sizes, their times), `solve` was as short as the best solver or shorter in 25. LKH was 0.02 points ahead in one and fast-tsp 0.03 and 0.01 points ahead in two, all with fixed ends.

**2027-01-01, rerun pending:** the user decided to make the 5,000-city rows fair ("Yeah make it fair"): reading the converted text matrix had counted as solver time, so some `no path` entries came from our conversion. The results linked above are from before this change and stay until the rerun.

- linkern: its own `-t` starts after reading, so only the kill cutoff gets the reading time on top. LKH on free ends: limit and cutoff get it on top.
- The time is that of a run of the program itself that hardly searches (linkern `-R 0`, LKH without prices with a 1 ms limit), the longest over the 5,000-city matrices, kept in `results/paths22-read-times.json`. It includes the start and first tour or candidates, in the solver's favour.
- Also affected: OR-Tools (its clock now starts after it has taken in the matrix) and the choice of LKH's matrix settings at 5,000 cities, which was made under the same handicap.
- Rerun, only those rows (the old ones stay in the `.jsonl`, the report takes the later ones), from this folder, about 1 hour. Then update the results file and this ticket:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22.jsonl
```

Before it, run `test_paths.py` under the build lock: the change has not been run yet.

## Comments

**2026-12-31, phase 1:** harness `paths.py`, `test_paths.py`.

- `solve` (fixed, free) and OR-Tools (fixed) take paths themselves. Everyone else gets an added city; LKH with fixed ends gets coordinates with a locked edge.
- Against fast-tsp, linkern, LKH and OR-Tools. **GA-EAX and cuOpt are left out, the user chose this on 2026-12-31:** both already lost clearly on round trips, cuOpt fails or returns near-random tours above about 2,200 cities on this card (ticket 21), and GA-EAX costs much time.
- Uniform and clustered, 200 / 1,000 / 5,000 cities (0.2 and 1 s; 1 and 10 s; 1, 10 and 60 s), 3 seeds, fixed and free ends. No start-only.
- linkern: four copies; fast-tsp, solve: four threads; OR-Tools once on one core.
- LKH: ticket 19's setup (3.0.15, `THREADS = 4`, `RUNS = 4`, 90% of the time, no prices). Matrices (free ends) cannot have its Delaunay candidates: the script first tries `ALPHA` and `POPMUSIC`, with and without prices, two initial tours, on instances of another seed, and takes the best per size and time (`results/paths22-lkh-settings.jsonl`).
- Nobody gets extra time: a solver without a path in time is `no path` in the table. In time as in ticket 19: 1.1 times the limit plus 1 s. Reading the converted matrix counts for linkern and LKH, which matters most with 5,000 cities and short times; linkern gets `-t` at 90% of the limit, like LKH.

**Verified:** an earlier version passed its 20 tests and a smoke run. The version without GA-EAX and cuOpt and with ticket 19's LKH: 23 tests pass and it was reviewed before the measurement.

Phase 2, from this folder, after rebasing on `main`. Build and test, then the measurement (about 2 hours, estimated from the time limits, choosing LKH's settings included):

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 bash -c 'cargo build --release --manifest-path lib-run/Cargo.toml && PYTHONPATH=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/lib/python3.14/site-packages uv run --offline --no-project --python 3.14 --with pytest pytest -q -p no:cacheprovider test_paths.py'
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python paths.py run results/paths22.jsonl
```

`paths.py run` takes the three locks itself, in the agreed order, and waits for them.
