# Gate check, several cores, 2026-12-25 04:50

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, all cores, also with one thread. Runner at f826ed5.

**The machine was busy at the start:** load average 1.15

Median cost over 3 seeds.

| Instance | Mode | Budget | 1 thread | 4 threads | Difference | Result |
|---|---|---|---|---|---|---|
| E100k.0 | tour | 10 s | 226830664 | 226548224 | -0.125% | passed |
| E100k.0 | fixed | 10 s | 226810445 | 226556863 | -0.112% | passed |
| E100k.0 | start | 10 s | 226824752 | 226530728 | -0.130% | passed |
| E100k.0 | free | 10 s | 226849890 | 226551433 | -0.132% | passed |
| pla85900 | tour | 10 s | 143520089 | 143286529 | -0.163% | passed |
| pla85900 | fixed | 10 s | 143463806 | 143283400 | -0.126% | passed |
| pla85900 | start | 10 s | 143493552 | 143131493 | -0.252% | passed |
| pla85900 | free | 10 s | 143478638 | 143205920 | -0.190% | passed |

- Rule tour, lower median cost with 4 threads than with 1: **PASSED**
- Rule fixed, lower median cost with 4 threads than with 1: **PASSED**
- Rule start, lower median cost with 4 threads than with 1: **PASSED**
- Rule free, lower median cost with 4 threads than with 1: **PASSED**

**Gate for several cores: PASSED**
