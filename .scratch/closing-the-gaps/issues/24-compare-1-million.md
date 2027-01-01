# 24: Compare at 1 million cities

**What to build:** `solve` against linkern and LKH at 1 million cities, uniform and clustered, with little and with more time.

**Blocked by:** 19

**Status:** resolved

- [x] Several time limits, from below 0.1 ms per city upwards. A solver without a tour by the limit counts as `no tour`.
- [x] Peak memory of each is recorded. Runs that do not fit into the RAM one at a time are listed.
- [x] Measured at night, one benchmark at a time, every command with a memory limit.

## Answer

[Results](../results/2027-01-01-million.md): uniform (E1000000.11) and clustered (C1000000.11), 20 to 500 s (0.02 to 0.5 ms per city), 3 seeds, four cores, 120 runs. Percent is above the best tour of all runs, not above an optimum.

- **20 and 50 s:** only `solve` has a tour (2.06 and 1.36% uniform, 6.77 and 2.53% clustered).
- **100 and 200 s:** `solve` is shortest; linkern is behind (0.74 against 0.58% and 0.42 against 0.29% uniform, 2.45 against 0.87% and 1.63 against 0.71% clustered). LKH has no tour.
- **500 s:** uniform, LKH is shortest (2.0.12 0.001%, 3.0.15 0.011%, `solve` 0.112%, linkern 0.167%). Clustered, `solve` is shortest (0.062%, LKH 0.405 and 0.472%, linkern 0.881%).
- **Memory:** `solve` at most 1.4 GB, linkern 1.1 GB, LKH 2.0.12 3.3 GB, LKH 3.0.15 3.8 GB (each for all its processes together). Every run fit into the 5 GB it had.
- Measured on 2027-01-01 from 04:46 to 10:45, one benchmark at a time, every run with a memory limit. The two `solve` runs from before the reading correction were kept (commit `6fbedcf`, same library as `8657fa5`).

## Comments

**2026-12-31, prepared, not measured yet:** `million.py` (tests: `test_million.py`, 7 passed; smoke run on pr1002: all three solvers found the optimum).

Runs: E1000000.11 and C1000000.11, 20, 50, 100, 200 and 500 s (0.02 to 0.5 ms per city), 3 seeds, `solve` on four threads, linkern and LKH as four copies. Each run has 8 GB for all its copies together, and the script waits while less than that is free (6 GB was available while preparing, so close what is not needed). Peak memory is that of the whole run.

As in the earlier public comparison, a run is killed after twice the time plus 5 s; a tour by then counts, and the report shows the longest wall time. A solver without a tour is a result, not run again: the table says `no tour`, with the reason if it was memory or a crash. linkern's `-t` and LKH's limit do not count all of their preparation.

Before measuring: rebase on `main`, and put ticket 19's LKH into `LKH`, `LKH_COPIES` and `LKH_LINES`. A threaded build needs its time limit checked (CPU or wall time). If 19 picks copies with merged tours (`MERGE_TOUR_FILE`), `measure` needs a second step.

About 5 hours (4.4 h of time limits), at most 10 h if every run goes on until it is killed. From `.scratch/closing-the-gaps/`:

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 cargo build --release -q -j2 --manifest-path lib-run/Cargo.toml
```

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python -B million.py results/2026-12-31-million.jsonl
```

The second command takes the three benchmark locks itself and goes on after a stop. `million.py report FILE` prints the table again.

**2027-01-01, rules before measuring** (replacing those above): LKH is ticket 19's setup (`THREADS = 4`, `RUNS = 4`, without prices) in both 3.0.15 and 2.0.12. A run is killed at 1.1 times the limit plus 1 s; linkern's `-t` and LKH's `TOTAL_TIME_LIMIT` are 0.9 times the limit. Reading the file is not charged: each program's cutoff, and LKH's limit (which starts before reading), are longer by its reading time, measured first as in ticket 22 and kept in `results/2027-01-01-million-read-times.json`. Each run has 5 GB, as about 6 GB are free. About 6.5 hours. No results of earlier runs are reused: none used these rules. Same command, with `results/2027-01-01-million.jsonl`.

**2027-01-01, reading time corrected:** the first run was stopped after six results, because the reading time of linkern (44 s) and LKH (15 s) included work on the tour: linkern's whole first optimisation pass, LKH's candidates and first tour. Now only reading counts, on the 1 million city files (the longer of both): `solve` 0.30 s (all of `lib-run` outside the call, so also its start and writing the tour), linkern 0.28 s (until the k-d tree starts), LKH 3.0.15 0.60 s and 2.0.12 0.53 s (until it prints that the file is read). linkern and LKH were measured again, the two results of `solve` stay.

Ticket 22 used the old method on 5,000-city matrices, and its allowance also held work on the tour. Parse only against what it used: linkern 0.8 s against 1.07 to 1.27 s, LKH 1.3 s against 2.22 s. So 0.3 to 0.5 s of linkern's and 0.9 s of LKH's were no reading. Not run again.
