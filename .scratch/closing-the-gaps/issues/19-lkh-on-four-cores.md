# 19: LKH at its best on four cores

**What to build:** The public comparison runs LKH the strongest way it can use four cores. So far it ran as four independent copies of 2.0.11, although official threaded builds exist (`LKH-2-Threads`, `LKH-3-Threads`).

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] Find out from the source and the parameter guide what the threads of the newest LKH speed up, and which parameters turn them on.
- [ ] Compare on a few public instances: the threaded build, four independent copies, and four copies whose tours are merged (`MERGE_TOUR_FILE`). Each gets four cores and the same wall-clock time, with and without prices.
- [ ] Rerun all public instances and times against the strongest of them, on the newest LKH.
- [ ] linkern stays at four independent copies: its documentation shows no parallel mode. Say so on the performance page.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31:** LKH 2.0.12 and 3.0.15 with threads are built in `.scratch/tsp-solver/bench/work/lkh-threads/` (parameter `THREADS`; the runs are merged at the end). Rebuild with `.scratch/tsp-solver/bench/work/install-19-21.sh`.
