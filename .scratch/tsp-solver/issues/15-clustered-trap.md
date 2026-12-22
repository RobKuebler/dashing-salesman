# Find out why the search gets stuck on clustered cities

Type: prototype
Status: open
Blocked by: 13
Map: ../map.md

## Question

What keeps the search about 1.3% above the best known tour on 10,000 clustered cities, and what fixes it cheaply?

On C10k.0 the version from ticket 13 gives 1.42% at 10 s and 1.29% at 60 s (LKH 0.48 and 0.13). All 60 s runs end between 1.21 and 1.34, merged ones included. Without prices, ticket 07 ranged from 0.40 to 1.41. So more time does not help, and the tours probably share a wrong route between clusters (not confirmed).

- First compare a stuck tour with LKH's: are the differences a few long edges between clusters, or many small ones?
- Every run starts from the same greedy tour. Try starts that differ from run to run. Starting from the nearest-city tour did not help in tuning.
- Which of ticket 13's changes made 60 s worse: prices, kicks or temperature? They were only benchmarked together.

Tune on several generated clustered instances and seeds, not on C10k.0. Keep the 1.5 GB memory cap, and do not make uniform instances worse.
