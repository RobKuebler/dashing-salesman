# 21: Compare with cuOpt

**What to build:** `solve` against NVIDIA cuOpt on this laptop's GTX 1650 (4 GB), on the public instances, up to the largest size that fits.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] cuOpt runs a TSP on the GPU, and its tour is scored by the same code as the others.
- [x] Its settings are chosen in its favour. The time counted for `solve` and cuOpt starts at the same point, and the page says where.
- [x] The sizes that fail are listed with the reason (GPU memory, RAM, time).
- [x] The page names the graphics card: a larger one would change the result.
- [x] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31:** cuOpt 26.10.1 is installed in `~/.cache/dashing-salesman-cuopt-venv`. A 200-city round trip ran on the GTX 1650.

**2026-12-31, phase 1:** [cuopt_compare.py](../cuopt_compare.py) and [its test](../test_cuopt_compare.py) are written. The four tests pass, `lib-run` is built, and a smoke run (berlin52 at 1 s) gave the optimum 7542 for both, cuOpt after 1.02 s. A size too large for the GPU was not tried, so naming its failure "GPU memory" rests on the error text containing "out of memory". About 3 hours, if cuOpt fits up to roughly 10,000 to 18,000 cities; this is a guess.

A solver without a tour by twice the time is written as `no tour` and not tried again.

Before the night:

- voxtype must be off: it holds 1.5 of the 4 GB, and the script refuses to start. It was stopped on 2026-12-31 on the user's word, and the coordinating session starts it again after all benchmarks.
- If `dashing-salesman` changed on `main`: `git rebase origin/main`, then build again, from the repository root:

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 cargo build --release -j1 --manifest-path .scratch/closing-the-gaps/lib-run/Cargo.toml
```

**2026-12-31, why cuOpt's tours are nearly random from 3,038 cities** (run stopped after 118 results to look). Our matrix and indexing are right: cuOpt's own objective equals our score. In the installed commit (08234d62), a plain TSP starts from a shuffled order (`adapted_generator.cu`), and its only local search is the sliding move (`local_search.cu`). That move's GPU kernel needs shared memory that grows with the tour; if the card refuses it, the move is skipped without a message (`sliding_tsp.cu`, `set_shmem_of_kernel`). The GTX 1650 allows 64 KiB per block. On generated uniform cities it still works at 2,200 and no longer at 2,300, and 60 s instead of 10 s changes nothing at 2,500. That the refused memory is the cause is read from the code and fits the limit; it was not observed directly.

Tried on generated instances (1,000 to 3,000 cities), nothing chosen:

- Solver settings: Python offers the time limit and logging only, no seed, population or neighbourhood.
- A nearest-neighbour start (`add_initial_solutions`): same objective as without, to the digit.
- A capacity that never binds, which takes the routing code instead of the TSP code: worse at 1,000 (25.2 against 24.2 million at 10 s) and fails from 2,000.

Not tried: several vehicles, because joining their routes would be our own algorithm, not cuOpt's. So the old runs stay.

**2026-12-31, reused `solve` runs** (user's yes): for pla85900, E100k.0 and C100k.0 at 10, 60 and 300 s, the nine `solve` results come from [ticket 20's runs](../results/2026-12-31-ga-eax.jsonl) of the same day (same machine, call, cores and library code). They have **one seed**, not three, and are marked `*` in the tables.

**Measuring command** (goes on after a stop). The runs themselves get 10 GB of the 15, because cuOpt needs the whole matrix in RAM:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue ~/.cache/dashing-salesman-cuopt-venv/bin/python .scratch/closing-the-gaps/cuopt_compare.py run .scratch/closing-the-gaps/results/2026-12-31-cuopt.jsonl
```

**2026-12-31, stopped by the user.** Results: [2026-12-31-cuopt.md](../results/2026-12-31-cuopt.md). The GPU and `solve` runs end here, with no follow-up trials; do not run the command above without asking. Not tried: cuOpt from d18512 (18,512 cities) up and on xmc10150 at 300 s. Which memory ran out at 10,000 cities is unknown. For ticket 26: cuOpt's numbers belong to this 4 GB card.
