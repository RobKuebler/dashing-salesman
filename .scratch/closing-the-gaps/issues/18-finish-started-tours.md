# 18: Do not throw away started tours

**Question:** With very many cities, `solve` starts tours that it cannot finish in time and throws them away. Does it get better if it finishes them, without getting worse on smaller instances?

**Blocked by:** nothing

**Status:** ready-for-agent

- [ ] A thread may only *begin* a tour within the third of the time that is for making tours. A tour that has begun is finished and used, as long as the total time allows.
- [ ] As a second variant: the estimate of how long a tour takes also counts the greedy start, not only the local search.
- [ ] No rule that depends on the number of cities or the time per city.
- [ ] Measured at night on large and on smaller instances, against `main`.
- [ ] Merged only if both rules below hold. Otherwise the branch stays unmerged, and this ticket says why.
- [ ] The wrong explanation for 1 million cities is corrected in [ticket 17](17-cross-the-kicked-tours.md) and on the performance page, whatever the result is.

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
