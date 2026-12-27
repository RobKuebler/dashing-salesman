# Gate check, asymmetric instances, 2026-12-27 04:34

Version 1.0.0, wheel `dashing_salesman-1.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8413539aac9aa4dd). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at 05aedb9.

**The machine was busy at the start:** load average 1.14

Prototype dc9f9aa with --mode mix.

stilt1000: average over 12 instances, one seed each; after a miss, ten new seeds each.
The others:
Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | ftv170 | tour | 1 s | proto | 0.000 | 0.327 | - | - | passed |
| 1 | rbg443 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | proto | 0.251 | 0.194 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | proto | 0.010 | 0.041 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | proto | 0.014 | 0.010 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rbg443 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | proto | 0.033 | 0.038 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | proto | 0.009 | 0.009 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | proto | 0.003 | 0.006 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 1 | ftv170 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rbg443 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | rtilt1000.20 | tour | 1 s | limit | 0.251 | 0.350 | - | - | passed |
| 1 | disk1000.20 | tour | 1 s | limit | 0.010 | 0.350 | - | - | passed |
| 1 | shop1000.20 | tour | 1 s | limit | 0.014 | 0.350 | - | - | passed |
| 1 | super1000.20 | tour | 1 s | limit | 0.000 | 0.350 | - | - | passed |
| 1 | ftv170 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rbg443 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 1 | rtilt1000.20 | tour | 10 s | limit | 0.033 | 0.100 | - | - | passed |
| 1 | disk1000.20 | tour | 10 s | limit | 0.009 | 0.100 | - | - | passed |
| 1 | shop1000.20 | tour | 10 s | limit | 0.003 | 0.100 | - | - | passed |
| 1 | super1000.20 | tour | 10 s | limit | 0.000 | 0.100 | - | - | passed |
| 2 | code253 | tour | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 1 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000 | tour | 1 s | proto | 0.850 | 0.762 | - | - | passed |
| 2 | stilt1000 | fixed | 1 s | proto | 0.947 | 0.855 | - | - | passed |
| 2 | stilt1000 | start | 1 s | proto | 0.583 | 0.636 | - | - | passed |
| 2 | stilt1000 | free | 1 s | proto | 0.692 | 0.786 | - | - | passed |
| 2 | code253 | tour | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | fixed | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | start | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | code253 | free | 10 s | proto | 0.000 | 0.000 | - | - | passed |
| 2 | stilt1000 | tour | 10 s | proto | 0.147 | 0.149 | - | - | passed |
| 2 | stilt1000 | fixed | 10 s | proto | 0.412 | 0.254 | 0.357 | 0.298 | passed on repeat |
| 2 | stilt1000 | start | 10 s | proto | 0.068 | 0.153 | - | - | passed |
| 2 | stilt1000 | free | 10 s | proto | 0.172 | 0.211 | - | - | passed |

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 1.

- Rule 1, within the limit and no worse than the prototype: **PASSED**
- Rule 2, code253, and stilt1000 on average, no worse than the prototype: **PASSED**

**Gate for asymmetric instances: PASSED**
