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

**2026-12-31, phase 1:** [cuopt_compare.py](../cuopt_compare.py) and [its test](../test_cuopt_compare.py) are written. **Neither has run yet** (the ticket 18 benchmark was running). About 3 hours, if cuOpt fits up to roughly 10,000 to 18,000 cities; this is a guess.

Before the night, all from the repository root:

1. `git rebase origin/main`
2. Stop voxtype: it holds 1.5 of the 4 GB, and the script refuses to start. The user agreed on 2026-12-31 to stopping it for the cuOpt runs only. Run `systemctl --user stop voxtype` before the smoke run, and `systemctl --user start voxtype` after the measuring command, also if it fails.
3. Build and test:

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 cargo build --release -j1 --manifest-path .scratch/closing-the-gaps/lib-run/Cargo.toml
```
```bash
cd .scratch/closing-the-gaps && flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --with numpy --with pytest pytest -q test_cuopt_compare.py
```

4. Smoke run (one instance at 1 s, checks cuOpt's API; delete its file afterwards). The script takes the three locks itself, so no `flock` around it:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 ~/.cache/dashing-salesman-cuopt-venv/bin/python .scratch/closing-the-gaps/cuopt_compare.py run /tmp/cuopt-smoke.jsonl smoke
```

**Measuring command** (goes on after a stop). The runs themselves get 10 GB of the 15, because cuOpt needs the whole matrix in RAM:

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 -p OOMPolicy=continue ~/.cache/dashing-salesman-cuopt-venv/bin/python .scratch/closing-the-gaps/cuopt_compare.py run .scratch/closing-the-gaps/results/2026-12-31-cuopt.jsonl
```
