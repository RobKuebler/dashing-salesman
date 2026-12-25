# Gate check, lower bound, 2026-12-25 19:35

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at d14f7cf.

**The machine was busy at the start:** load average 2.56

The gap is to the optimal or best known tour. In path modes it is to a path found in 1 s, and not judged.

| Instance | Mode | Time | At most | Bound | Tour or path | Gap | Result |
|---|---|---|---|---|---|---|---|
| pcb3038 | tour | 0.13 s | 1 s | 136552 | 137694 | 0.84% | passed |
| fnl4461 | tour | 0.18 s | 1 s | 181521 | 182566 | 0.58% | passed |
| xmc10150 | tour | 0.55 s | 1 s | 27948 | 28387 | 1.57% | passed |
| E10k.0 | tour | 0.48 s | 1 s | 71342025 | 71865826 | 0.73% | passed |
| C10k.0 | tour | 0.53 s | 1 s | 32757451 | 33001034 | 0.74% | passed |
| d18512 | tour | 0.88 s | 10 s | 641944 | 645238 | 0.51% | passed |
| E31k.0 | tour | 1.73 s | 10 s | 126437853 | 127282138 | 0.67% | passed |
| C31k.0 | tour | 1.84 s | 10 s | 59131610 | 59545390 | 0.70% | passed |
| pla85900 | tour | 5.36 s | 10 s | 141661081 | 142382641 | 0.51% | passed |
| E100k.0 | tour | 6.29 s | 10 s | 224274371 | 225784127 | 0.67% | passed |
| C100k.0 | tour | 6.55 s | 10 s | 103861875 | 104617752 | 0.73% | passed |
| pla33810 | tour | 1.88 s | 10 s | 65633155 | 66048945 | 0.63% | passed |
| E10k.0 | fixed | 0.45 s | 1 s | 71337712 | 72077548 | 1.04% | passed |
| E10k.0 | start | 0.45 s | 1 s | 71323224 | 72149539 | 1.16% | passed |
| E10k.0 | free | 0.46 s | 1 s | 71308558 | 72146575 | 1.18% | passed |
| C10k.0 | fixed | 0.49 s | 1 s | 32721396 | 33370451 | 1.98% | passed |
| C10k.0 | start | 0.49 s | 1 s | 32589080 | 33025120 | 1.34% | passed |
| C10k.0 | free | 0.50 s | 1 s | 32483006 | 32980522 | 1.53% | passed |

**Gate for the lower bound: PASSED**
