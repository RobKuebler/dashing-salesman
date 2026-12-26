# 02: Search on after 4 edges

**Spec:** [spec.md](../spec.md). Reasons: [research on linkern and LKH](../research.md#linkern).

**Question:** Does the search find shorter tours if it continues where it now stops at 4 edges, alone or together with longer kick walks?

**What to build:** Only in `tsp-solver/prototype-core-search/`, about 100 lines. If no exchange of up to 4 edges gains at a city, keep the valid one with the largest partial gain and search on from it once, with full breadth, up to 7 or 8 edges. As now, nothing is written before the whole move is known to gain.

**Blocked by:** none

**Status:** wontfix

- [x] The new search passes the prototype's self-test, which checks every move against a full recalculation.
- [x] `circuit.py` can make circuits on a regular grid, with most edges equally long, like pla85900.
- [x] **First night,** pla33810, E100000.11 and C100000.11, 60 s, two seeds, from the flags of `proto-array` in `bench.py`. About 40 minutes:
  - as it is
  - `--steps 50`
  - `--tail 8`, the narrow chain the prototype already has
  - `--tail 8 --steps 50`
  - the new search
  - the new search with `--steps 50`
- [x] The same night records excess and time after the first local search, before any kick, on E10000.11 and E100000.11. About 0.25% means the kicks are the weak point, 0.6% or more the descent.
- [x] **Dropped for good** if no variant gains 0.1 points on pla33810.
- [ ] **Second night,** only if one does: at least five seeds on fresh generated instances (uniform, clustered, circuits on a grid) at 1, 10 and 60 s, and pla33810 again. Uniform and clustered may lose at most 0.02 points.
- [x] The user decides whether it goes into the library.

## Comments

**2026-12-26, opened.** Moves of 5 edges were rejected twice (tickets 07 and 13 of the design). This is something else: the breadth stays small, and only the best dead end is continued. Two seeds cannot show a difference of 0.02 points, so the limit for uniform and clustered instances is only checked in the second night.

**2026-12-26, code ready, nothing measured.** In the prototype and in `circuit.py`:

- **`--on N`**, off by default: if no exchange of up to 4 edges gains at a city, the search goes on once from the best dead end, up to N edges (7 or 8). It uses the breadths of `--breadth` again from the start, and repeats the last one if they run out. "Best dead end" means the valid exchange of exactly 4 edges with the largest partial gain. Shorter ones are left out, because everything one or two steps beyond them was already searched.
- **First local search:** the line on stderr already had `descent_cost` and `descent_s`. `descent_cost` still contained the city prices. It is now the real tour cost, comparable with `cost`.
- **`circuit.py N SEED grid`:** circuits on a regular grid. About 90% of the pins have their second nearest neighbour exactly one grid step away (pla85900: 85%). Without `grid` the output is unchanged.

Setup. The binary lies in this branch's worktree; elsewhere, build it with `cargo build --release -j1` in `prototype-core-search` and change the path:

```bash
W=/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work
P=/home/robert/Projects/dashing-salesman/.claude/worktrees/gaps-t02-t03-search-f443a1/.scratch/tsp-solver/prototype-core-search/target/release/proto
# proto FILE SECONDS SEED TEMP [flags]: the flags of proto-array in bench.py; of a flag given twice, the last one counts
proto() {
  local f=$1 t=$2 s=$3 temp=$4; shift 4
  flock /home/robert/.cache/dashing-salesman-build.lock taskset -c 2 prlimit --as=1500000000 $P $f --budget $t --seed $s --out ${OUT:-/dev/null} \
    --cand 8 --quad 2 --breadth 8,8,3 --kick walk --steps 10 --temp $temp --aim 8 --runs 1 --ascent 100 --step 1 --decay 0.01 --hop 0.6 --repair 0 "$@"
}
```

TEMP is 0.1 per ms of budget per city, kept between 0.1 and 1, as in `bench.py`: 0.1775 for pla33810 at 60 s, 0.1 for 100,000 cities at 60 s, 0.1 for 10,000 at 10 s, 0.6 for 10,000 at 60 s.

First night, 36 runs of 60 s. For the first instance and seed 1; the same six lines with `$W/tune/E100000.11.tsp 60 1 0.1` and `$W/tune/C100000.11.tsp 60 1 0.1`, and all again with seed 2:

```bash
proto $W/inst/pla33810.tsp 60 1 0.1775
proto $W/inst/pla33810.tsp 60 1 0.1775 --steps 50
proto $W/inst/pla33810.tsp 60 1 0.1775 --tail 8
proto $W/inst/pla33810.tsp 60 1 0.1775 --tail 8 --steps 50
proto $W/inst/pla33810.tsp 60 1 0.1775 --on 8
proto $W/inst/pla33810.tsp 60 1 0.1775 --on 8 --steps 50
```

First local search: read from the first line for E100000.11, plus one more run: `proto $W/tune/E10000.11.tsp 10 1 0.1`. Add `--on 8` to see what the deeper search changes.

**Reading the output,** one line on stderr:

- `cost=`: the final cost. Excess = 100 * (cost / reference - 1), references in `bench.py` and `tune.py`.
- `descent_cost:`: cost after the first local search, before any kick. Excess as above.
- `descent_s:`: seconds from the start of the program to that point. The local search alone is `descent_s - t_start`, because `t_start` is when the starting tour was ready. `descent_s: 0` means the budget ended first.
- `by_k:`: moves written, by number of edges, from 0. Entries 5 to 8 are what `--on 8` found.

**Self-test:** build it with tiny blocks (`BLOCK=2 cargo build -j1 --profile quick --target-dir target/b2`), then `target/b2/quick/proto selftest --parts 4 --part 0` to `3`. `gapstest` alone runs only the checks of the new flags, in under a second. The self-test fails when searching on is broken on purpose: with a wrong partial gain, with a removed edge taken from the wrong side, and with the first 4 edges written before the whole move gains.

**2026-12-26, measured and dropped.** With [measure.py](../measure.py), one core, one run at a time. Nothing goes into the library; the user left the decision to the agent. The prototype's flags stay on `claude/gaps-t02-t03-search-f443a1` (`6ddd0d7`), only the grid circuits of `circuit.py` came to `main`.

**First round,** 60 s, percent against the plain run, seeds 1 and 2:

| Variant | pla33810 | E100000.11 | C100000.11 |
|---|---|---|---|
| `--steps 50` | -0.158, -0.057 | -0.016, -0.022 | +0.034, -0.049 |
| `--tail 8` | +0.070, +0.239 | -0.021, -0.010 | +0.249, +0.122 |
| `--tail 8 --steps 50` | +0.026, +0.052 | -0.001, +0.015 | +0.244, +0.207 |
| `--on 8` | +0.129, +0.141 | -0.031, -0.030 | -0.050, +0.017 |
| `--on 8 --steps 50` | -0.118, +0.004 | -0.045, -0.047 | -0.045, -0.054 |

- **The deeper search is dropped:** it makes pla33810 longer, and with longer walks it gains less there than those alone. The 0.05% it gains with them on the two instances with 100,000 cities is not what this ticket asks for. It more than halves the number of kicks there (177,520 instead of 449,188).
- **Longer walks** gain 0.107 points on average on pla33810, so they got the second round.

**First local search,** seed 1, excess over the best known tour: E10000.11 1.22% after 0.01 s, E100000.11 1.05% after 0.16 s; with `--on 8` 0.77% after 0.03 s and 0.67% after 0.32 s. So by the measure above the local search is the weak point before the kicks, but the kicks make up for it: with `--on 8` the final tour is as long on E10000.11 (10 s) and 0.03% shorter on E100000.11.

**Second round, longer walks,** in the library with the new temperature of route kicks (ticket 01), against its walks of 10 steps, fresh instances:

| Instances | 30 steps | 50 steps |
|---|---|---|
| Uniform, 10,000, 10 s (8) | -0.010 ± 0.010% | -0.004 ± 0.009% |
| Clustered, 10,000, 10 s (8) | -0.087 ± 0.073% | -0.005 ± 0.066% |
| Grid, 10,000, 10 s (8) | +0.010 ± 0.021% | **+0.074 ± 0.021%** |
| Grid, 33,000, 60 s (4) | +0.006 ± 0.020% | +0.047 ± 0.036% |
| Uniform, 3,000, 1 s (8) | +0.006 ± 0.016% | +0.005 ± 0.010% |
| Clustered, 3,000, 1 s (8) | +0.032 ± 0.018% | +0.039 ± 0.047% |
| Grid, 3,000, 1 s (8) | -0.042 ± 0.048% | +0.059 ± 0.037% |

On circuits like pla85900, 50 steps are worse, and 30 steps show no clear gain. So what helped pla33810 belongs to that instance. Not done as planned: one or two seeds instead of five, no uniform or clustered instances at 60 s, and pla33810 was not run again. 30 steps on clustered instances with 10,000 cities are the only open hint, within its error.
