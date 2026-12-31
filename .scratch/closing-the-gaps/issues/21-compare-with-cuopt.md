# 21: Compare with cuOpt

**What to build:** `solve` against NVIDIA cuOpt on this laptop's GTX 1650 (4 GB), on the public instances, up to the largest size that fits.

**Blocked by:** None (can start immediately)

**Status:** ready-for-agent

- [ ] cuOpt runs a TSP on the GPU, and its tour is scored by the same code as the others.
- [ ] Its settings are chosen in its favour. The time counted for `solve` and cuOpt starts at the same point, and the page says where.
- [ ] The sizes that fail are listed with the reason (GPU memory, RAM, time).
- [ ] The page names the graphics card: a larger one would change the result.
- [ ] Measured at night, one benchmark at a time, every command with a memory limit.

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

**Measuring command** (goes on after a stop). The runs themselves get 10 GB of the 15, because cuOpt needs the whole matrix in RAM:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue ~/.cache/dashing-salesman-cuopt-venv/bin/python .scratch/closing-the-gaps/cuopt_compare.py run .scratch/closing-the-gaps/results/2026-12-31-cuopt.jsonl
```
