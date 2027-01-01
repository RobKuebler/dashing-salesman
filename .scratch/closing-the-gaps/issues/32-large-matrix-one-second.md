# 32: Large matrices with 1 s: the tour must not be much longer than the rivals'

**What to build:** On a matrix of about 11,000 places with 1 s, `solve` returns a tour at least as short as fast-tsp's.

**Blocked by:** 30

**Status:** ready-for-agent

- [ ] First log where the time goes (reading the matrix in, candidates, prices, first tour, local search) and why two seeds gave the same length.
- [ ] Check other large matrices too (random costs, asymmetric 10,000) and whether release 1.0.0 did the same.
- [ ] Built test-first and reviewed before merging. Nothing gets worse at 10 and 60 s or on smaller instances.
- [ ] Measured with one benchmark at a time, every command with a memory limit.
- [ ] The performance page is updated (until fixed, it states this weakness).

## Comments

**2027-01-01, user:** "make a ticket to fix the very bad 1s run. this shouldn't be!" From the running measurement of ticket 30 (German municipalities by road), percent above the best tour so far: at 1 s `solve` 26.05, fast-tsp 5.20; LKH, linkern and OR-Tools had no tour. At 10 s `solve` 0.80 and at 60 s 0.00 are the best. Seeds 1 and 2 at 1 s both gave 5,899,524 (not looked into: perhaps the time runs out and the first tour comes back).
