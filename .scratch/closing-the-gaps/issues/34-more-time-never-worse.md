# 34: Large matrices: more time must not give a longer tour

**What to build:** On a large matrix, `solve` with 3 to 5 s returns a tour at least as short as with 1 s.

**Blocked by:** 32

**Status:** ready-for-agent

- [ ] Germany by road: 2, 3.4, 4 and 5 s are no worse than 1 s (3.3% above the best tour of ticket 30).
- [ ] The other large matrices of ticket 32 (symmetrised, random, distances, service times) likewise.
- [ ] Nothing gets worse at 10 and 60 s or on smaller instances.
- [ ] The search with reversals takes its candidates and its first tour from the arcs that are already known, as the search for coordinates does, instead of going through the whole matrix again.
- [ ] The passes over the matrix that remain use all threads, and the rule from ticket 32 that depends on seconds per entry goes.
- [ ] Symmetric matrices likewise.
- [ ] Built test-first and reviewed before merging. Measured with one benchmark at a time, every command with a memory limit.
- [ ] The performance page is updated: the "Known limits" entry goes.

## Comments

**2027-01-01, user:** "Yes fix this, this shouldn't happen". Measured after ticket 32: Germany 4,835,361 at 1 s, 5,064,431 at 3.4 s, 4,975,016 at 4 s, 4,719,265 at 8 s. Below 2.5e-8 s per matrix entry (2.9 s here) `solve` takes the cheap way; just above it, preparing the matrix leaves too little time to search.

**2027-01-01, user:** no rules with magic numbers such as "this way up to 7 s": the same architecture as everywhere else, no hacks. "Do all three" (the three boxes above).

**Cause** (profile of Germany by road with 10 s): price rounds 2.3 s, single-threaded passes over the matrix about 2 s, candidates for the search with reversals 3.0 s and its first tour 1.4 s, both by going through the whole matrix again, all searches together about 1.3 s. With 5 s, the time ran out during those candidates. Solving the assignment problem itself takes 0.1 s.

**Tried and dropped:** starting the guided search from the tour of the cheap one (random costs worse), trying the cheap search first (random costs 15% worse at 3.4 s), a share of 20% of the time for the assignment problem (Germany 23% above the best at 1 s).
