# Gate check, asymmetric instances, 2026-12-26 00:17

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 6bf1bf764028407f). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at 324ad90-dirty.

**The machine was busy at the start:** process 1512390 (chrome) uses 21% of a core; load average 3.74

Prototype dc9f9aa with --mode mix.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | ftv170 | tour | 1 s | proto | 0.000 | 0.327 | - | - | passed |
| 1 | rbg443 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | proto | 0.256 | 0.221 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | proto | 0.145 | 0.062 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | proto | 0.014 | 0.016 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | proto | 0.018 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rbg443 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | proto | 0.058 | 0.063 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | proto | 0.026 | 0.009 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | proto | 0.007 | 0.007 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rbg443 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | limit | 0.256 | 0.350 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | limit | 0.145 | 0.350 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | limit | 0.014 | 0.350 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | limit | 0.018 | 0.350 | - | - | passed |
| 1 | ftv170 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rbg443 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | limit | 0.058 | 0.100 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | limit | 0.026 | 0.100 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | limit | 0.007 | 0.100 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 2 | code253 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 1 s | proto | 0.714 | 0.742 | - | - | passed |
| 2 | stilt1000.20 | fixed | 1 s | proto | 0.457 | 0.650 | - | - | passed |
| 2 | stilt1000.20 | start | 1 s | proto | 1.105 | 1.025 | - | - | passed |
| 2 | stilt1000.20 | free | 1 s | proto | 1.193 | 1.295 | - | - | passed |
| 2 | code253 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 10 s | proto | 0.552 | 0.278 | 0.343 | 0.215 | FAILED |
| 2 | stilt1000.20 | fixed | 10 s | proto | 0.094 | 0.083 | - | - | passed |
| 2 | stilt1000.20 | start | 10 s | proto | 0.349 | 0.358 | - | - | passed |
| 2 | stilt1000.20 | free | 10 s | proto | 0.446 | 0.251 | 0.401 | 0.345 | passed on repeat |

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 2.

- Rule 1, within the limit and no worse than the prototype: **PASSED**
- Rule 2, code253 and stilt1000.20, no worse than the prototype: **FAILED**

**Gate for asymmetric instances: NOT PASSED**
