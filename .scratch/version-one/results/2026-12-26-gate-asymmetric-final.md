# Gate check, asymmetric instances, 2026-12-26 03:43

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 781802405eb427ed). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at 0f337f6.

**The machine was busy at the start:** load average 1.11

Prototype dc9f9aa with --mode mix.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | ftv170 | tour | 1 s | proto | 0.000 | 0.327 | - | - | passed |
| 1 | rbg443 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | proto | 0.233 | 0.206 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | proto | 0.009 | 0.041 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | proto | 0.012 | 0.009 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rbg443 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | proto | 0.033 | 0.035 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | proto | 0.026 | 0.017 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | proto | 0.006 | 0.006 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rbg443 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | limit | 0.233 | 0.350 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | limit | 0.009 | 0.350 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | limit | 0.012 | 0.350 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | ftv170 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rbg443 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | limit | 0.033 | 0.100 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | limit | 0.026 | 0.100 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | limit | 0.006 | 0.100 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 2 | code253 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 1 s | proto | 0.703 | 0.713 | - | - | passed |
| 2 | stilt1000.20 | fixed | 1 s | proto | 0.641 | 0.741 | - | - | passed |
| 2 | stilt1000.20 | start | 1 s | proto | 0.942 | 0.933 | - | - | passed |
| 2 | stilt1000.20 | free | 1 s | proto | 0.961 | 0.873 | - | - | passed |
| 2 | code253 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000.20 | tour | 10 s | proto | 0.642 | 0.299 | 0.293 | 0.271 | passed on repeat |
| 2 | stilt1000.20 | fixed | 10 s | proto | 0.286 | 0.112 | 0.233 | 0.093 | FAILED |
| 2 | stilt1000.20 | start | 10 s | proto | 0.549 | 0.312 | 0.385 | 0.478 | passed on repeat |
| 2 | stilt1000.20 | free | 10 s | proto | 0.456 | 0.158 | 0.266 | 0.426 | passed on repeat |

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 4.

- Rule 1, within the limit and no worse than the prototype: **PASSED**
- Rule 2, code253 and stilt1000.20, no worse than the prototype: **FAILED**

**Gate for asymmetric instances: NOT PASSED**
