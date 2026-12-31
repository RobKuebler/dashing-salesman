# 20: Compare with GA-EAX

**What to build:** `solve` against [GA-EAX](https://github.com/nagata-yuichi/GA-EAX) on the public instances. The public code has one thread, so four copies with different seeds run at once and the best tour counts.

**Blocked by:** None (can start immediately)

**Status:** resolved

- [x] Population and offspring settings are chosen in favour of GA-EAX for each time limit, not only its recommended 300 and 30, which may be too large to finish in time.
- [x] The best tour found so far counts when the time is up. If the program only writes it at the end, change that and record the change.
- [x] Short and long time limits, including longer than 60 s, where GA-EAX should be strong.
- [x] The version for little memory is used where the normal one does not fit (about 5.3 GB at 25,000 cities).
- [x] Measured at night, one benchmark at a time, every command with a memory limit.

## Comments

**2026-12-31:** GA-EAX is built in `.scratch/tsp-solver/bench/work/ga-eax/GA-EAX-main/GA_EAX_1.0/{Normal,Large}/jikken`.

**2026-12-31, phase 1 (nothing measured yet):** `eax_compare.py` and `test_eax_compare.py` are written and reviewed. The 11 tests pass, and a smoke run on pcb3038 (solve and GA-EAX 30/10, 1 and 5 s) built both programs and made its report.

**User's decisions, 2026-12-31:**
- Shorter measurement, both cuts: 1 seed instead of 3 on the small instances, and no 1800 s limit on the large ones. **All results rest on a single seed.**
- A solver that cannot finish in time is marked "no tour" in the table. It is not tried again or given more time. `solve`'s tour only counts if its call took at most 1.05 times the limit plus 0.1 s. A crash is not the same: it is listed as failed and the next `run` tries it again.

Change to GA-EAX, made by `prepare` on a copy in `work/ga-eax-anytime/`:
- It writes every new best tour at once (initial population, after each child, after each generation), by rename. Before, only at the end of a run.
- The seed comes from `SEED` instead of the fixed 1111.
- A second Large build for `CEIL_2D` (pla85900), as its error message asks.

Choices:
- Four copies (one thread each) against `solve` on four cores. GA-EAX's clock includes reading and preprocessing, `solve`'s not reading the file.
- Settings (population/offspring) 10/10 (up to 60 s only), 30/10, 100/30, 300/30. The report takes the best per instance and time.
- Small instances (pcb3038 to d18512): 1, 10, 60, 300 s. Large (pla85900, E100k.0, C100k.0): 10, 60, 300 s, only 30/10. One seed everywhere. Expect "no tour" at the shorter limits: its preprocessing is quadratic.
- Normal version if four copies fit in the free memory and one in 3 GB, else Large. The results name the version used.

Commands, from this worktree's `.scratch/closing-the-gaps/`, after rebasing onto main. First the tests (about half a minute):

```bash
flock /home/robert/.cache/dashing-salesman-build.lock nice -n 19 systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --with numpy --with pytest pytest -q -p no:cacheprovider test_eax_compare.py
```

Then build and measure (**about 3 hours**). The script takes the three locks itself, so no `flock` around it. A second `run` goes on after a stop and retries failed runs (not "no tour").

```bash
systemd-run --user --scope -q -p MemoryMax=3G -p MemorySwapMax=0 uv run --no-project --with numpy python eax_compare.py prepare
```

```bash
systemd-run --user --scope -q -p MemoryMax=1G -p MemorySwapMax=0 -p OOMPolicy=continue uv run --no-project --with numpy python eax_compare.py run results/eax_compare.jsonl
```

**2026-12-31, measured:** [results](../results/2026-12-31-ga-eax.md). `solve` is ahead at 1 and 10 s everywhere, GA-EAX is ahead at 300 s on the three instances up to 10,150 cities (by at most 0.004 points). The run went from about 17:15 to 20:03 on the coordinator's go, so in the evening rather than at night, with no other session building or measuring.
