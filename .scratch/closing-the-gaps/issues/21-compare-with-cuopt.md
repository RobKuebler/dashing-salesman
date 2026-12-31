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
