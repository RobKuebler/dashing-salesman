# stilt1000.20: main against the version before ticket 27 and the prototype, 2026-12-25

`compare.py stilt`: seeds 1 to 10, one core, wheels `97bdad5` (new) and `45719ec` (before27), prototype `dc9f9aa` with `--mode mix`. Cost of new against the other, mean ± standard error over seeds; positive is worse.

```
new against proto: stilt1000.20 tour 1 s: +0.442 ± 0.144%, worse in 9 of 10, failed 0
new against proto: stilt1000.20 tour 10 s: +0.326 ± 0.083%, worse in 9 of 10, failed 0
new against proto: stilt1000.20 fixed 10 s: +0.191 ± 0.095%, worse in 9 of 10, failed 0
new against before27: stilt1000.20 tour 1 s: +0.335 ± 0.096%, worse in 8 of 10, failed 0
new against before27: stilt1000.20 tour 10 s: +0.265 ± 0.074%, worse in 9 of 10, failed 0
new against before27: stilt1000.20 fixed 10 s: +0.219 ± 0.053%, worse in 10 of 10, failed 0
```
