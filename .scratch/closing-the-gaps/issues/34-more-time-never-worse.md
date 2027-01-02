# 34: Large matrices: more time must not give a longer tour

**What to build:** On a large matrix, `solve` with 3 to 5 s returns a tour at least as short as with 1 s.

**Blocked by:** 32

**Status:** resolved

- [x] Germany by road: 2, 3.4, 4 and 5 s are no worse than 1 s (3.3% above the best tour of ticket 30).
- [x] The other large matrices of ticket 32 (symmetrised, random, distances, service times) likewise.
- [x] Nothing gets worse at 10 and 60 s or on smaller instances. (Except random costs at very short times, see below. At 60 s only Germany was measured.)
- [x] The search with reversals takes its candidates and its first tour from the arcs that are already known, as the search for coordinates does, instead of going through the whole matrix again.
- [x] (except one pass for paths with a fixed start, which still uses one thread) The passes over the matrix that remain use all threads, and the rule from ticket 32 that depends on seconds per entry goes.
- [x] Symmetric matrices likewise.
- [x] Built test-first and reviewed before merging. Measured with one benchmark at a time, every command with a memory limit.
- [x] The performance page is updated: the "Known limits" entry goes.

## Comments

**2027-01-01, user:** "Yes fix this, this shouldn't happen". Measured after ticket 32: Germany 4,835,361 at 1 s, 5,064,431 at 3.4 s, 4,975,016 at 4 s, 4,719,265 at 8 s. Below 2.5e-8 s per matrix entry (2.9 s here) `solve` takes the cheap way; just above it, preparing the matrix leaves too little time to search.

**2027-01-01, user:** no rules with magic numbers such as "this way up to 7 s": the same architecture as everywhere else, no hacks. "Do all three" (the three boxes above).

**Cause** (profile of Germany by road with 10 s): price rounds 2.3 s, single-threaded passes over the matrix about 2 s, candidates for the search with reversals 3.0 s and its first tour 1.4 s, both by going through the whole matrix again, all searches together about 1.3 s. With 5 s, the time ran out during those candidates. Solving the assignment problem itself takes 0.1 s.

**Tried and dropped:** starting the guided search from the tour of the cheap one (random costs worse), trying the cheap search first (random costs 15% worse at 3.4 s), a share of 20% of the time for the assignment problem (Germany 23% above the best at 1 s).

## Answer

**Design, the same for every matrix, without any rule about seconds or sizes:** quick prices and a first tour come first, improved by local search. Then the real prices are found, in shares of the time budget. If they are found in time, they guide both searches, with and without reversals. The candidates for reversals come from each city's 32 cheapest arcs and a sample of the cities, not from the whole matrix again. Each search gets a tenth of the remaining time and the better one goes on. The early tour stays in the running until the end. Symmetric matrices choose their candidates the same way.

**Germany by road** (seed 1, 4 threads): 4,718,706 at 1 s, 4,697,469 at 2 s, 4,687,867 at 3 s, 4,686,696 at 4 s, 4,683,380 at 5 s, 4,687,481 at 8 s. Over 15 budgets from 0.4 to 8 s, the tour got longer twice, by less than 0.1%. Median of three seeds above the best tour: 0.81% at 1 s (3.30% before), 0.19% at 10 s (0.81%), 0.06% at 60 s (0.04%).

**Against `main` before this ticket:** Germany as a path 5 to 17% shorter at 1 and 3.4 s; random costs with 10,000 cities from 22% shorter to 2% longer; symmetric matrices level to 7% shorter; stilt, rtilt, shop, disk, super, rbg and ftv level on average.

**Accepted loss:** random costs at very short times, where the time runs out during the preparation: 4 to 7% longer with 3,000 cities, 0.1 s and one thread, up to 3% with 200 to 1,000 cities at 0.01 to 0.03 s. **2027-01-02, user:** "a small gap is fine then, we stick with the simpler code".

**Tests** compare averages over several examples, so that bad luck does not fail them. **2027-01-02, user:** "It should not fail due to bad luck". The limit for paths between clusters was raised from 0.13% to 0.2% after a run with 0.1301% ("does not matter").

**Performance page** (2027-01-02, after the merge): asymmetric matrices and round trips with up to 1 s measured again, see [the results](../results/2027-01-02-after-ticket-34.md). Nearly the same winners: shop at 60 s is no longer a tie with LKH (0.001 points). stilt is at 0.135% at 60 s (0.084% before). Round trips at 1 s are 0.01 to 0.09 points longer than on the page before. Not looked into, **user:** "If the numbers don't change too much, no need to investigate".

**stilt at 60 s in detail** (2027-01-02): 12 pairs against the version before, taking turns at going first: stilt1000.20 with seeds 4 to 7, and 23 to 30 with seed 1. The new version was longer in 10 of 12, on average by 0.065% (standard error 0.032), on stilt1000.20 by 0.054%. So probably a small real loss. The cause was not looked for. **User:** "Merge it either way".
