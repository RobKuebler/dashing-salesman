# 34: Large matrices: more time must not give a longer tour

**What to build:** On a large matrix, `solve` with 3 to 5 s returns a tour at least as short as with 1 s.

**Blocked by:** 32

**Status:** ready-for-agent

- [ ] Germany by road: 2, 3.4, 4 and 5 s are no worse than 1 s (3.3% above the best tour of ticket 30).
- [ ] The other large matrices of ticket 32 (symmetrised, random, distances, service times) likewise.
- [ ] Nothing gets worse at 10 and 60 s or on smaller instances.
- [ ] Built test-first and reviewed before merging. Measured with one benchmark at a time, every command with a memory limit.
- [ ] The performance page is updated: the "Known limits" entry goes.

## Comments

**2027-01-01, user:** "Yes fix this, this shouldn't happen". Measured after ticket 32: Germany 4,835,361 at 1 s, 5,064,431 at 3.4 s, 4,975,016 at 4 s, 4,719,265 at 8 s. Below 2.5e-8 s per matrix entry (2.9 s here) `solve` takes the cheap way; just above it, preparing the matrix leaves too little time to search.
