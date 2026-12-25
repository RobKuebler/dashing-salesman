# Gate check, asymmetric instances, 2026-12-25 04:01

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at f826ed5.

**The machine was busy at the start:** load average 1.12

Prototype dc9f9aa with --mode mix.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | ftv170 | tour | 1 s | proto | 0.000 | 0.327 | - | - | passed |
| 1 | rbg443 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | proto | 0.200 | 0.182 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | proto | 0.010 | 0.041 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | proto | 0.012 | 0.010 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rbg443 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | proto | 0.033 | 0.033 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | proto | 0.026 | 0.029 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | proto | 0.003 | 0.006 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rbg443 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | limit | 0.200 | 0.350 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | limit | 0.010 | 0.350 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | limit | 0.012 | 0.350 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | ftv170 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rbg443 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | limit | 0.033 | 0.100 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | limit | 0.026 | 0.100 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | limit | 0.003 | 0.100 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 2 | code253 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 1 s | proto | 0.809 | 0.457 | 0.922 | 0.669 | FAILED |
| 2 | stilt1000.20 | fixed | 1 s | proto | 0.706 | 0.897 | - | - | passed |
| 2 | stilt1000.20 | start | 1 s | proto | 0.836 | 1.272 | - | - | passed |
| 2 | stilt1000.20 | free | 1 s | proto | 1.005 | 0.417 | 0.644 | 0.693 | passed on repeat |
| 2 | code253 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 10 s | proto | 0.400 | 0.207 | 0.438 | 0.144 | FAILED |
| 2 | stilt1000.20 | fixed | 10 s | proto | 0.410 | 0.276 | 0.514 | 0.384 | FAILED |
| 2 | stilt1000.20 | start | 10 s | proto | 0.436 | 0.350 | - | - | passed |
| 2 | stilt1000.20 | free | 10 s | proto | 0.174 | 0.096 | - | - | passed |

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 4.

- Rule 1, within the limit and no worse than the prototype: **PASSED**
- Rule 2, code253 and stilt1000.20, no worse than the prototype: **FAILED**

**Gate for asymmetric instances: NOT PASSED**
