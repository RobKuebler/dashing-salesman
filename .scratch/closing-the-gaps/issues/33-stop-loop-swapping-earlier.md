# 33: Stop swapping loops earlier, so that the later steps get time

**What to build:** When `solve` combines its tours, the phase that swaps one good loop after the other ends once it hardly helps anymore. The saved time goes to the block stage and the kicks.

**Blocked by:** None

**Status:** needs-triage (an idea only: the user wants it written down, not built yet, 2027-01-01)

**What was seen:** one run each on uniform cities, 4 cores, from `.scratch/docs-ablation/trace-*.txt`. These are traces, not a benchmark.

| Cities | Limit | One loop after the other | Best tour in that phase | Kicks start |
|---|---|---|---|---|
| 1,000 | 5 s | 0.20 to 0.28 s | 23,052 to 23,037 | 0.52 s |
| 2,000 | 10 s | 0.43 to 0.89 s | 32,289 to 32,243 | 1.46 s |
| 10,000 | 10 s | 2.65 to 6.90 s | 71,816 to 71,613 | never |
| 10,000 | 30 s | 2.66 to 7.00 s | 71,816 to 71,613 | 10.9 s |

With 10,000 cities and 10 s, the best tour was at 71,615 by 4.63 s. The 2.3 s after that gained 2 more, and the mean of all tours went from 71,643 to 71,637. The block stage then gained 25 in its 1.3 s and was cut off by the time limit.

**Why:** in `Population::take_over` (`dashing-salesman/src/crossover.rs`) the phase only ends when all 300 tours together gain no more than `tolerance` in a generation, about 1e-7 of a mean edge. So a tiny gain in any one tour keeps it going. The phase before it, which swaps all good loops at once, already ends at a share of its first gain (`LEAST_GAIN`, 0.25).

**Idea:** end this phase too once a generation gains less than a small share of its own first gain. The share has to be measured, for example 1% and 0.1%.

**What could go wrong:**
- The next stage, single loops, may just do the left-over work itself, and then little time is saved.
- It may not help much: with 30 s, the combining finished and reached 71,583, against 71,584 with 10 s. So the gain at 10 s has to come from the kicks.
- Less equal tours at the start of the next stages may make those slower.

- [ ] Trace first: how much time is saved, and where it goes.
- [ ] Built test-first and reviewed before merging. Also checked for paths and asymmetric instances.
- [ ] Measured in a night run, one benchmark at a time: 5,000 and 10,000 cities at 10 s, and nothing gets worse at 1,000 and 2,000 cities or at 60 s.
- [ ] If merged, `docs/solve/index.md` is updated: the sentence "It ends once a generation gains nothing anymore." and the numbers of the example run.
