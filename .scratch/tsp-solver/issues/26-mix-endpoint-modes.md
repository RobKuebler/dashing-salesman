# Measure trying both asymmetric searches with fixed and free ends

Type: prototype
Status: resolved
Blocked by: 20
Map: ../map.md

## Question

Does trying both searches (ticket 25) work as well on asymmetric paths as on round trips?

- The search without reversals runs on a changed matrix, the one with reversals on the original with a locked edge or dummy city (ticket 17). `--mode mix` does not combine them: `atsp` hands the changed matrix to `both`, which ignores the other path.
- Compare the rule and trying both in all three path modes, on small instances (15 to 60 cities) and larger ones.
- How much memory do the two matrices take if rewritten in place?

## Answer

Decided on 2026-12-23 **without the user**, who was away and asked for the prototype work to go ahead.

**Yes. With fixed and free ends, trying both searches works as well as on round trips, so [ticket 25](25-asymmetric-pick.md) holds in every endpoint mode.** It needs one matrix, not two.

| | Ticket 14's rule | Never reversals | Trying both (`mix`) |
|---|---|---|---|
| 1,125 paths of 15 to 60 cities, 0.1 s: optimum missed | 27% | 4.4% | 3.3% |
| The same: mean and worst excess | 3.90%, 180% | 0.02%, 1.8% | 0.01%, 2.8% |
| 156 paths of 48 to 1,000 cities, 1 s: mean and worst excess | 0.26%, 8.0% | 0.29%, 12.1% | 0.09%, 1.7% |
| 24 of them, 10 s: mean and worst excess | 0.50%, 4.0% | - | 0.06%, 0.3% |
| Memory at 10,000 cities | - | - | 792 MiB, of which 763 are the matrix |

**Decided**

1. **Build it as in the prototype:** the bounds, the 7% mark, a tenth of the remaining time for each search, and the switch between them are the same as for round trips.
2. **The bounds are computed on the changed matrix** (ticket 17), the one the search without reversals uses.
3. **One matrix, rewritten in place** between the two searches. Going back needs the overwritten costs: three numbers per city for two fixed ends, one for a fixed start, none for two free ends.
4. **The shortcut for hidden symmetry stays for paths:** where one price per city makes the matrix symmetric, only the search with reversals runs. Trying both there was no better.

**Left for the user:** none of the six test instances for asymmetric solves ever tries both searches, and none of them is a path. [Ticket 27](27-asymmetric-gate.md) asks whether the release gate should change.

**What speaks against it**

- About 70 more lines, 40 of them for rewriting the matrix in place.
- Where the rule was right, `mix` loses a little: over the 156 larger paths it is better than the rule 34 times and worse 36 times, by at most 0.58 points. For fixed start and end at 10 s it was slightly behind on average (0.09 against 0.06, 8 instances, one run each).

## Findings (2026-12-23)

Code: `to_trip()`, `from_trip()` and `both()` in `main.rs` of [prototype-core-search](../prototype-core-search/), used by `--path fixed|start|free --mode mix`. Scripts and raw runs: `bench/work/t26/` (Git-ignored). One pinned core, one run at a time under the shared lock, every path rescored from the instance file. Fixed ends are the first and last city of the file.

### 15 to 60 cities

375 of ticket 20's instances (15 kinds, 5 sizes, 5 seeds) in three modes, 0.1 s, one run each. All 1,125 optima are proven by the exact solve on the changed matrix. Optimum missed, and mean excess:

| | Rule | Never reversals | Always reversals | Both, always | `mix` |
|---|---|---|---|---|---|
| Fixed start and end | 27%, 3.68% | 3.7%, 0.02% | 42%, 5.08% | 1.6%, 0.01% | 1.9%, 0.01% |
| Fixed start | 27%, 3.85% | 5.1%, 0.03% | 43%, 5.65% | 1.9%, 0.01% | 2.7%, 0.00% |
| Both ends free | 28%, 4.16% | 4.3%, 0.02% | 46%, 5.87% | 4.0%, 0.01% | 5.3%, 0.01% |
| Round trip (ticket 20, same instances and seed) | 30%, 3.97% | 4.3%, 0.03% | 42%, 5.21% | 2.1%, 0.00% | 2.4%, 0.01% |

- **The rule fails for the same reason as on round trips:** it picks reversals on random-like costs. Of its 308 misses, 121 are on the kinds `random` and `amat`, with up to 180% excess.
- **The 7% mark is right for paths too.** Below it (230 cases) the search with reversals was better only 10 times, all on instances with hidden symmetry, which take the shortcut anyway. Above it, it was better in 30 cases and worse in 294.
- By size, `mix` misses 0.4, 0.9, 3.6, 2.7 and 8.9% at 15, 20, 30, 40 and 60 cities.
- Both ends free is the hardest mode. 8 of its 20 misses are on `priced`, a kind with hidden symmetry (at most 0.45%).

### 48 to 1,000 cities

Ticket 20's 52 instances in three modes. Mean and worst excess in % above the best path seen in any run; the true excess is larger, most of all on amat.

| | Rule | Never reversals | `mix` |
|---|---|---|---|
| 1 s, 2 seeds: fixed start and end | 0.14 (1.8) | 0.44 (12.1) | 0.11 (1.7) |
| Fixed start | 0.32 (5.2) | 0.20 (1.6) | 0.08 (0.9) |
| Both ends free | 0.32 (8.0) | 0.22 (1.6) | 0.08 (1.3) |
| 10 s, 8 instances, 1 seed: fixed start and end | 0.06 (0.4) | - | 0.09 (0.3) |
| Fixed start | 0.74 (4.0) | - | 0.05 (0.2) |
| Both ends free | 0.70 (2.8) | - | 0.05 (0.2) |

- Round trips in ticket 20, measured the same way at 1 s: 0.29, 0.29 and 0.14.
- **Neither search alone is safe.** The rule's worst cases are code253 (6.6% on average with both ends free) and atex8 (4.0%). Never reversing costs 11% on atex8 with fixed ends and up to 1.4% on rtilt.
- `mix` is worst on atex8 (0.7 to 1.4% on average).
- Both searches were tried in 108 of all 336 runs, and each won often: the one with reversals 47 times, the one without 61 times.

### Memory and time at 10,000 cities

Made-up streets and stilt, 10 s, one run per mode, round trip included. **Peak memory is 791 or 792 MiB in all eight runs,** the same as for a round trip. The final search starts after 7.0 to 8.1 s, against 7.1 and 7.6 s for the round trips. Path costs are within 0.3% of the round trip's.

How the matrix is rewritten in place:

- **Fixed start and end:** the column into the start is overwritten with the column into the end, then the end's row and column are squeezed out. Undoing it runs back to front.
- **Fixed start:** the column into the start is set to zero.
- **Both ends free:** a row and a column of zeros are added. Reserve their space beforehand, or growing the matrix may need a second copy.
- The search with reversals keeps the original size, because the locked edge and the dummy city are not in the matrix.

### Hidden symmetry

- For paths, trying both instead of taking the shortcut missed 23 of 300 optima instead of 26 (15 to 60 cities), and was slightly worse at 300 to 1,000 cities (0.12 against 0.09, 8 instances, 2 seeds). So the shortcut stays.
- **Side finding, round trips too:** where the prices per city are about as large as the distances, the shortcut is 0.1 to 0.3% behind the search without reversals (2 of 8 instances). A likely cause is that the averaged costs still contain the price of each city. Prices from spanning trees are not the cure: better on six of the 8 instances or level, but 1.3 and 1.8% off on exactly these two. Not pursued.

### Checks

- `pathtest` passes, now with `both` and `mix` in all modes: every move rescored, and of 40 cases per mode with 12 to 14 cities `mix` misses one optimum in total (0.1%), the rule 11. It also checks the changed matrix entry by entry, and that the original comes back exactly.
- `asymtest` passes. Round trips with `mix` give the same tour as before on 7 instances with a fixed number of kicks.
- The symmetric search is not slower: same tours, -0.7%, -0.1% and -0.2% on three cases (one run each).

### Not measured, and caveats

- **A real road matrix,** as in ticket 20: it needs the user's permission for a download.
- 10,000 cities: two instances, one run each, and no comparison with the rule, whose path code still copies the matrix. The hidden-symmetry shortcut for paths copies it too, so its memory was not measured. It needs no copy in principle.
- Optima are only known up to 60 cities. LKH was not run.
- Fixed ends are arbitrary cities. Neighbouring ends were not looked at.
- The share of a tenth and the 7% mark were not tuned for paths.
