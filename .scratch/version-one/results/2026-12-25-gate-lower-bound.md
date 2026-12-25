# Gate check, lower bound, 2026-12-25 04:59

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at f826ed5.

**The machine was busy at the start:** load average 2.60

The gap is to the optimal or best known tour. In path modes it is to a path found in 1 s, and not judged.

| Instance | Mode | Time | At most | Bound | Tour or path | Gap | Result |
|---|---|---|---|---|---|---|---|
| pcb3038 | tour | 0.13 s | 1 s | 136552 | 137694 | 0.84% | passed |
| fnl4461 | tour | 0.18 s | 1 s | 181521 | 182566 | 0.58% | passed |
| xmc10150 | tour | 0.55 s | 1 s | 27948 | 28387 | 1.57% | passed |
| E10k.0 | tour | 0.49 s | 1 s | 71342025 | 71865826 | 0.73% | passed |
| C10k.0 | tour | 0.54 s | 1 s | 32757451 | 33001034 | 0.74% | passed |
| d18512 | tour | 0.90 s | 10 s | 641944 | 645238 | 0.51% | passed |
| E31k.0 | tour | 1.76 s | 10 s | 126437853 | 127282138 | 0.67% | passed |
| C31k.0 | tour | 1.89 s | 10 s | 59131610 | 59545390 | 0.70% | passed |
| pla85900 | tour | 5.56 s | 10 s | 141661081 | 142382641 | 0.51% | passed |
| E100k.0 | tour | 6.51 s | 10 s | 224274371 | 225784127 | 0.67% | passed |
| C100k.0 | tour | 6.75 s | 10 s | 103861875 | 104617752 | 0.73% | passed |
| pla33810 | tour | 1.94 s | 10 s | 65633155 | 66048945 | 0.63% | passed |
| E10k.0 | fixed | 0.45 s | 1 s | 71337712 | 72129006 | 1.11% | passed |
| E10k.0 | start | 0.46 s | 1 s | 71323224 | 72118151 | 1.11% | passed |
| E10k.0 | free | 0.46 s | 1 s | 71308558 | 72116845 | 1.13% | passed |
| C10k.0 | fixed | 0.50 s | 1 s | 32721396 | 33251779 | 1.62% | passed |
| C10k.0 | start | 0.50 s | 1 s | 32589080 | 33091607 | 1.54% | passed |
| C10k.0 | free | 0.50 s | 1 s | 32483006 | 32954454 | 1.45% | passed |

**Gate for the lower bound: PASSED**
