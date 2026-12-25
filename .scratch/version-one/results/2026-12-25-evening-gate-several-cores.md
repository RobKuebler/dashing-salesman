# Gate check, several cores, 2026-12-25 19:26

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, all cores, also with one thread. Runner at d14f7cf.

**The machine was busy at the start:** process 1390595 (chrome) uses 40% of a core; load average 1.04

Median cost over 3 seeds.

| Instance | Mode | Budget | 1 thread | 4 threads | Difference | Result |
|---|---|---|---|---|---|---|
| E100k.0 | tour | 10 s | 226819590 | 226550377 | -0.119% | passed |
| E100k.0 | fixed | 10 s | 226797444 | 226509978 | -0.127% | passed |
| E100k.0 | start | 10 s | 226793468 | 226554787 | -0.105% | passed |
| E100k.0 | free | 10 s | 226855195 | 226583418 | -0.120% | passed |
| pla85900 | tour | 10 s | 143481069 | 143228355 | -0.176% | passed |
| pla85900 | fixed | 10 s | 143460859 | 143214297 | -0.172% | passed |
| pla85900 | start | 10 s | 143593373 | 143208278 | -0.268% | passed |
| pla85900 | free | 10 s | 143532611 | 143161686 | -0.258% | passed |

- Rule tour, lower median cost with 4 threads than with 1: **PASSED**
- Rule fixed, lower median cost with 4 threads than with 1: **PASSED**
- Rule start, lower median cost with 4 threads than with 1: **PASSED**
- Rule free, lower median cost with 4 threads than with 1: **PASSED**

**Gate for several cores: PASSED**
