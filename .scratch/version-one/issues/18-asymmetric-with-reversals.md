# 18: Asymmetric search with reversals, and the choice between both

**Spec:** [section 7](../../tsp-solver/spec.md). Reasons: design tickets [14](../../tsp-solver/issues/14-asymmetric-search.md), [25](../../tsp-solver/issues/25-asymmetric-pick.md) and [26](../../tsp-solver/issues/26-mix-endpoint-modes.md).

**What to build:** `solve` picks the better of two searches for each asymmetric round trip. Nearly symmetric matrices, where the search without reversals is weak, get good tours too.

**Blocked by:** 17

**Status:** ready-for-agent

- [x] The search with reversals is the symmetric matrix search on the average of both directions. The exact cost of a reversal comes from running sums in blocks of 128, tested against a full recalculation.
- [x] If one price per city makes the matrix symmetric, only the search with reversals runs.
- [x] If the assignment bound is at most 7% below the 1-tree value, only the search without reversals runs. If it is further below, both get a tenth of the remaining time, and the better one continues from its tour.
- [x] One matrix is rewritten in place between the two searches, with the space for a dummy city reserved beforehand. After both rewrites, the matrix is as it was, within rounding.
- [ ] 10,000 cities need about 0.8 GB besides the user's own matrix. The measured value is noted under `## Comments`.
- [x] In fixed-kicks mode the share of time for trying both searches is fixed too, so results stay repeatable.
- [x] Tests cover all three outcomes of the choice, and the quality limit from section 11 holds with the choice switched on.

## Comments

**2026-12-24, built.** Only the memory at 10,000 cities is still to be measured, see the end.

**Where things are,** all in `dashing-salesman/src/`:

- `asymmetric.rs`: `Choice::new` says which searches a matrix gets, and `find_round_trip` runs them. `AveragedArcs` holds the mean of both directions above the diagonal and half the difference below it.
- `search.rs`: `Costs::SKEWED` marks costs whose directions differ, and `Costs::skew` says by how much. `gain_from_skews` is what a move gains or loses because it reverses stretches. The cheaper direction of the tour always counts.
- `running_sums.rs`: the sums in blocks of 128. They are added up afresh after as many updates as there are cities, so rounding errors do not pile up.
- `watch.rs`: `tenth_for_two` shares out the time or the kicks. With `k` fixed kicks, each search gets `k / 10` to try, and the better one the rest.

**Where this differs from section 7. The spec should say so:**

- **If one price per city makes the matrix symmetric, the search needs prices.** The spec takes the plain mean of both directions. That is right for the cost of a tour, but if service times are much larger than the distances, the same few cities are candidates everywhere, and the temperature is far too high. Tours were then up to about 290% too long. So the prices of the assignment problem are added first. In 12 settings with 200 cities and 1,000 kicks, tours were then at most 0.32% too long on average, against 1.4 to 11.4% without reversals. The price is that the assignment problem runs here too, which took the prototype 0.7 to 6.3 s at 10,000 cities. **Not compared on more than 200 cities.** Design ticket 14 found that prices made a symmetric matrix of 3,000 clustered cities much worse (C3000.11, from 0.00 to 4.10% at 1 s), though with prices from 1-trees on top. So C3000.11 with a small service time should be compared with plain C3000.11 on an idle machine. If it is worse, prices should only be added where the shares per city are large.
- **The matrix is not calculated back.** Between the searches, the one working copy is filled again from the matrix that the `Instance` keeps. It is then exactly as it was, not only within rounding. It is still one block of memory, with room for a dummy city.

**The memory box depends on what "the user's own matrix" means.** `solve` holds one working copy, 0.8 GB at 10,000 cities by calculation. The `Instance` keeps its own copy, as section 3 asks. Besides that one, 0.8 GB is what `solve` adds. Besides the NumPy array it is 1.6 GB, unless the user deletes the array. Getting to 0.8 GB there would mean rewriting the `Instance`'s matrix during `solve`. This needs a decision.

**Known weak spot:** large service times raise the value of the 1-tree and the assignment bound alike, so the share between them shrinks. Nearly symmetric costs with large service times can therefore stay below 7% and only get the search without reversals.

**Checked:** searches with fixed kicks return the same results on symmetric instances as before, to the last bit: 5,151 results on up to 10,000 cities, also with two threads. On nearly symmetric costs with 200 cities, 2,000 kicks and 4 seeds, tours were 0.4 to 0.9% above the lower bound, against 0.7 to 2.2% without reversals.

**To measure on an idle machine.** From the root of the repository, with the instances in `.scratch/tsp-solver/bench/work/`:

```bash
uvx --from 'maturin>=1.16,<2' maturin build --release --locked --out dist
```

```bash
uv run --no-project --with numpy --with dist/dashing_salesman-*.whl python .scratch/tsp-solver/bench/matrix_time_and_memory.py --solve 10 .scratch/tsp-solver/bench/work/inst/{E10k.0,C10k.0}.tsp
```

The rows "asymmetric" try both searches, the rows "service" are the symmetric case. The script was tried on tiny instances only.
