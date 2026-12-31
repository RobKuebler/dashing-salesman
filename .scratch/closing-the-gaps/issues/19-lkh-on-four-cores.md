# 19: LKH at its best on four cores

**What to build:** The public comparison runs LKH the strongest way it can use four cores. So far it ran as four independent copies of 2.0.11, although official threaded builds exist (`LKH-2-Threads`, `LKH-3-Threads`).

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Find out from the source and the parameter guide what the threads of the newest LKH speed up, and which parameters turn them on.
- [x] Compare on a few public instances: the threaded build, four independent copies, and four copies whose tours are merged (`MERGE_TOUR_FILE`). Each gets four cores and the same wall-clock time, with and without prices.
- [x] Rerun all public instances and times against the strongest of them, on the newest LKH.
- [x] linkern stays at four independent copies: its documentation shows no parallel mode. Say so on the performance page.
- [x] Measured at night, one benchmark at a time, every command with a memory limit.

## Answer

**The strongest LKH setup, for tickets 22 to 24: LKH 3.0.15, `THREADS = 4`, `RUNS = 4`, without prices.** One process on four cores, with `TOTAL_TIME_LIMIT` at 90% of the time (the rest is for merging the four tours):

```
THREADS = 4
RUNS = 4
MAX_TRIALS = 1000000000
TOTAL_TIME_LIMIT = <0.9 times the limit>
CANDIDATE_SET_TYPE = DELAUNAY PURE
EXTRA_CANDIDATES = 4
INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA
SUBGRADIENT = NO
```

Delaunay candidates need coordinates. For matrices (ticket 23, and paths given as matrices) keep the threads and take other candidates; this was not measured.

[Results](../results/2026-12-31-lkh-cores.md):

- Without prices beats with prices everywhere. With prices, only pcb3038 at 10 s had a tour in time.
- Four threads beat merged copies, which beat four independent copies, in the mean. On E10k.0 at 60 s, merged copies were 0.002 points ahead of the threads.
- LKH 2.0.12 ranks first: equal to 3.0.15 to three decimals on five of the seven cells, better on pcb3038 at 1 s (0.023 against 0.027) and on E100k.0 at 60 s (0.166 against 0.190). 3.0.15 was taken because it is the newest. Ticket 24 may want to run 2.0.12 as well.
- On all 29 public cases against `solve`: `solve` shorter in 20, equal to three decimals in 3, LKH shorter in 6 (C10k.0 and E100k.0 at 60 s, fnl4461 from 1 s).
- linkern has no parallel mode: nothing about threads in its source, so it stays at four copies. The performance page already says that it uses one core; its statement that LKH does too is for ticket 26.
- Measured in the afternoon, not at night, on the user's go-ahead; alone on the machine, every command with a memory limit.

## Comments

**2026-12-31:** LKH 2.0.12 and 3.0.15 with threads are built in `.scratch/tsp-solver/bench/work/lkh-threads/` (parameter `THREADS`; the runs are merged at the end). Rebuild with `.scratch/tsp-solver/bench/work/install-19-21.sh`.

**2026-12-31, what the threads speed up** (`SRC/Threads.c`, `README.txt` and the parameter comments in `SRC/ReadParameters.c`, both versions):

- `THREADS = n` (default 1) turns them on. All times are then wall-clock.
- The `RUNS` are made in parallel and their tours merged at the end (`FINAL_MERGE`, default yes, by EAX). With `RUNS = 1` there is nothing to run in parallel, so the script uses `RUNS = 4`.
- LKH's subgradient ascent does not look at the time limit. A tour that is not there after 1.1 times the limit plus 1 s therefore does not count, for every solver.
- The POPMUSIC tours and the alpha-values of the candidate sets are computed in parallel. The subgradient ascent ("prices") is not in that list.
- With `POPULATION_SIZE > 1` the threads share one population; with `SUBPROBLEM_SIZE > 0` the subproblems are solved in parallel instead. Neither is compared.
- Each thread holds its own copy of the problem.
- Merging starts after the runs stop, so it comes on top of `TOTAL_TIME_LIMIT`. "merged" and "threads" therefore get 90% of the time, and the wall time of every run is recorded.

**Measuring** ([lkh_cores.py](../lkh_cores.py), about 3 hours): first 12 setups (2.0.12 and 3.0.15; four copies, four copies merged, `THREADS = 4`; with and without prices) on 7 cells with 3 seeds, then all public instances and times against the strongest setup of the newest LKH (3.0.15) and `solve`. If a 2.0.12 setup ranks higher, decide then. The strongest is the one with the fewest runs without a tour, then the shortest mean. Run from the worktree of this ticket, rebased on `origin/main`, first build `lib-run` and run the tests (passed on 2026-12-31, as did a shrunken run of the whole script):

```bash
cd .scratch/closing-the-gaps && flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 sh -c 'cargo build --release --manifest-path lib-run/Cargo.toml && uv run --no-project --python 3.14 --with numpy --with pytest pytest -q -p no:cacheprovider test_lkh_cores.py'
```

Then the measurement. The script takes the three benchmark locks itself, so no `flock` around it:

```bash
cd .scratch/closing-the-gaps && systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue /home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work/venv/bin/python lkh_cores.py results/2026-12-31-lkh-cores.jsonl
```

It goes on after a stop.
