# Clustered instances: main against the prototype, 2026-12-25

`compare.py clusters`: generated clustered instances (`portcgen`, seeds 1 to 20 per size, none of the benchmark's), one run per instance with solver seed 1, one core, wheel `97bdad5`, prototypes `d1d3fbe` (tour) and `9486fc7` (paths). The modes and budgets are those that missed in the gate. Cost of new against the prototype, mean ± standard error over instances; positive is worse. No run failed.

```
new against proto: C10000 fixed 1 s: +0.002 ± 0.080%, worse in 13 of 20, failed 0
new against proto: C10000 tour 1 s: +0.096 ± 0.109%, worse in 13 of 20, failed 0
new against proto: C10000 start 10 s: +0.030 ± 0.082%, worse in 7 of 20, failed 0
new against proto: C10000 tour 60 s: +0.168 ± 0.085%, worse in 12 of 20, failed 0
new against proto: C31623 tour 10 s: +0.056 ± 0.049%, worse in 11 of 20, failed 0
new against proto: C31623 tour 60 s: +0.011 ± 0.041%, worse in 11 of 20, failed 0
new against proto: C100000 tour 60 s: -0.000 ± 0.030%, worse in 9 of 20, failed 0
```
