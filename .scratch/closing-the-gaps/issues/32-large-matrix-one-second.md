# 32: Large matrices with 1 s: the tour must not be much longer than the rivals'

**What to build:** On a matrix of about 11,000 places with 1 s, `solve` returns a tour at least as short as fast-tsp's.

**Blocked by:** 30

**Status:** resolved

- [x] First log where the time goes (reading the matrix in, candidates, prices, first tour, local search) and why two seeds gave the same length.
- [x] Check other large matrices too (random costs, asymmetric 10,000) and whether release 1.0.0 did the same.
- [x] Built test-first and reviewed before merging. Nothing gets worse at 10 and 60 s or on smaller instances.
- [x] Measured with one benchmark at a time, every command with a memory limit.
- [x] The performance page is updated (until fixed, it states this weakness).

## Comments

**2027-01-01, user:** "make a ticket to fix the very bad 1s run. this shouldn't be!" From the running measurement of ticket 30 (German municipalities by road), percent above the best tour so far: at 1 s `solve` 26.05, fast-tsp 5.20; LKH, linkern and OR-Tools had no tour. At 10 s `solve` 0.80 and at 60 s 0.00 are the best. Seeds 1 and 2 at 1 s both gave 5,899,524 (not looked into: perhaps the time runs out and the first tour comes back).

## Answer

**Where the time went** (Germany, 1 s): copying the matrix 0.4 s, assignment problem 0.9 s, candidates and prices 0.4 s, first tour 0.1 s, then no time for the local search; the call took 1.9 s. Both seeds gave the same length because that first tour does not depend on the seed.

**Others:** random costs (10,000), symmetrised road times and plain distances (11,000) did the same; distances plus service times (5,000) did not. Release 1.0.0 gave the same results.

**Fix:** if the whole budget is below 2.5e-8 s per matrix entry (`watch.rs`), the candidates are each city's cheapest edges without prices, and an asymmetric matrix is searched without reversals.

| 1 s, 4 threads, seed 1 | before | after |
|---|---|---|
| Germany by road | 5,899,524 | 4,835,361 |
| Germany, symmetrised | 5,394,679 | 4,711,631 |
| random costs, 10,000 | 9,092,556 | 3,219,775 |
| distances, 11,000 | 8,593,050 | 7,589,564 |
| distances plus service times, 5,000 | 255,494,354 | 255,525,287 |

At 10 s nothing changed on these. Smaller instances (200 to 3,000) were compared at budgets down to 1 ms. Not measured again at 60 s: the switch cannot happen there below 49,000 cities. Germany on the performance page: 3.30% above the best tour at 1 s (seeds 1 to 3), fast-tsp 5.48%.

Distances plus service times with 11,000 cities: at 1 s 556,654,758 before (after 2.5 s) and 555,833,083 now (1.0 s), at 4 s the same.

**Known limits:** between the switch (2.9 s on Germany) and about 5 s, a large matrix still takes the old way and gets a worse tour than with 1 s (Germany at 3.4 s: 5,064,431 against 4,835,361). If the budget is too short even for the cheapest edges, a symmetric matrix overruns by up to about that budget.
