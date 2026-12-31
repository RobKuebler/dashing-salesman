# 18: Do not throw away started tours

**Question:** With very many cities, `solve` starts tours that it cannot finish in time and throws them away. Does it get better if it finishes them, without getting worse on smaller instances?

**Blocked by:** nothing

**Status:** ready-for-human

- [x] A thread may only *begin* a tour within the third of the time that is for making tours. A tour that has begun is finished and used, as long as the total time allows.
- [x] As a second variant: the estimate of how long a tour takes also counts the greedy start, not only the local search.
- [x] No rule that depends on the number of cities or the time per city.
- [x] Measured at night on large and on smaller instances, against `main`.
- [ ] Merged only if both rules below hold. Otherwise the branch stays unmerged, and this ticket says why.
- [x] The wrong explanation for 1 million cities is corrected in [ticket 17](17-cross-the-kicked-tours.md) and on the performance page, whatever the result is.

## When it gets merged

The user, 2026-12-31: only if it helps on large instances and does not worsen the results below 100,000 cities. The second point is the important one. In numbers, fixed before measuring:

1. **Below 100,000 cities, nothing gets worse.** Mean over all instances not above 0, and for each time per city the mean of the uniform and that of the clustered instances at most 0.02 points above `main`. The same for tiny clusters far apart and for matrices. If a group is over it, it is measured again with 10 new seeds, and that result counts.
2. **From 100,000 cities, it helps.** The mean at 1 million cities is better by more than twice its standard error, and at 100,000 cities no worse than 0.02 points.

If only the first one holds, it is not merged.

## Known

- E1000000.11, 60 s, four cores: the first tour was ready after 25.4 s. Making others took until 36.9 s, and none was finished. Then 23 s of kicks gained 0.29%. That was the build before the last fixes of ticket 17. The current one gets nearly the same result (724.12 against 724.16 million), so it probably still wastes that time. This was not logged.
- Since ticket 17, a thread does not begin a tour if its last one, or at first the local search of the first tour, took longer than what is left of the third. That is too low: the greedy start is missing, and the first tour did not have to share the memory with other threads.
- With C1000000.11, combining 5 tours took all of the 22.7 s that were left, so no kicks came after it. More tours can therefore also cost something.
- **Ticket 17 gives a wrong reason** for the loss at 1 million cities. The first local search ran on one core before that ticket too. What changed is what comes after it: kicks in pieces before, and now more tours, combining them, and kicks on the whole tour.

## Comments

## Results, 2026-12-31

Variant 1 ("finish") is on the branch `finish-started-tours`, not merged. Variant 2 ("estimate") only exists as a switch for measuring, in [finish_tours_switches.patch](../finish_tours_switches.patch). Measured by day on the user's word, four cores, [finish_tours.sh](../finish_tours.sh), checked by [merge_rules.py](../merge_rules.py). Raw numbers: [first run](../results/2026-12-31-finish-tours.jsonl), [measured again](../results/2026-12-31-finish-tours-again.jsonl).

Mean percent against `main` ± standard error, below 0 is shorter:

| Cities | finish | estimate | both |
|---|---|---|---|
| below 100,000 | -0.088 ± 0.049 | +0.034 ± 0.026 | -0.074 ± 0.049 |
| 100,000 | -0.086 ± 0.044 | +0.008 ± 0.019 | -0.071 ± 0.042 |
| 1 million | -0.602 ± 0.352 | +0.058 ± 0.037 | -0.594 ± 0.352 |

- Counting the greedy start does not help, so it is dropped.
- **Rule 2:** at 100,000 cities it holds on average; with 0.1 and 0.3 ms per city alone, finish is 0.02 to 0.1% longer. At 1 million cities every one of the 6 cases got shorter, but the mean is 1.7 standard errors and not 2. The user accepted 1.7 after seeing the results (2026-12-31), so the rule was changed afterwards.
- **Rule 1:** 5 groups of finish were over the limit and measured again with 10 new seeds. 4 are now below 0. **Matrices at 0.3 ms per city stay over it: +0.047 ± 0.062.** Nearly all of it is one instance, random asymmetric costs with 1,500 cities: 1.0% longer in the first run, 0.76% with the new seeds. random asymmetric with 500 cities is 0.11% longer.

So by the rules fixed before measuring, it is not merged.


**2026-12-31:** The user decided not to merge and to leave the ticket open. The code stays on `finish-started-tours` (commit fcbc4bb), not reviewed yet. Open: why random asymmetric costs get worse. A guess, not checked: finishing more tours leaves too little time to improve the result.
