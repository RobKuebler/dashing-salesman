# Gate check, coordinates, 2026-12-26 06:26

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 2b1d31b771db9f05). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at 7f3e3cf.

**The machine was busy at the start:** load average 1.55

Prototype d1d3fbe, paths 9486fc7.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pcb3038 | tour | 1 s | proto | 0.310 | 0.285 | 0.355 | - | passed |
| 1 | fnl4461 | tour | 1 s | proto | 0.240 | 0.181 | - | - | passed |
| 1 | xmc10150 | tour | 1 s | proto | 0.969 | 0.814 | 0.912 | - | passed |
| 1 | E10k.0 | tour | 1 s | proto | 0.413 | 0.386 | - | - | passed |
| 1 | C10k.0 | tour | 1 s | proto | 0.731 | 0.589 | - | - | passed |
| 1 | d18512 | tour | 1 s | proto | 0.489 | 0.467 | - | - | passed |
| 1 | pcb3038 | tour | 10 s | proto | 0.225 | 0.085 | 0.218 | 0.100 | FAILED |
| 1 | fnl4461 | tour | 10 s | proto | 0.088 | 0.093 | - | - | passed |
| 1 | xmc10150 | tour | 10 s | proto | 0.493 | 0.292 | 0.428 | 0.321 | FAILED |
| 1 | E10k.0 | tour | 10 s | proto | 0.224 | 0.203 | - | - | passed |
| 1 | C10k.0 | tour | 10 s | proto | 0.532 | 0.818 | - | - | passed |
| 1 | d18512 | tour | 10 s | proto | 0.180 | 0.158 | - | - | passed |
| 1 | pcb3038 | tour | 60 s | proto | 0.041 | 0.030 | - | - | passed |
| 1 | fnl4461 | tour | 60 s | proto | 0.036 | 0.042 | - | - | passed |
| 1 | xmc10150 | tour | 60 s | proto | 0.271 | 0.127 | 0.201 | 0.118 | passed on repeat |
| 1 | E10k.0 | tour | 60 s | proto | 0.102 | 0.074 | - | - | passed |
| 1 | C10k.0 | tour | 60 s | proto | 0.262 | 0.256 | - | - | passed |
| 1 | d18512 | tour | 60 s | proto | 0.083 | 0.071 | - | - | passed |
| 1 | E31k.0 | tour | 10 s | proto | 0.289 | 0.278 | - | - | passed |
| 1 | C31k.0 | tour | 10 s | proto | 0.693 | 0.548 | 0.717 | 0.483 | FAILED |
| 1 | pla85900 | tour | 10 s | proto | 0.836 | 0.977 | - | - | passed |
| 1 | E100k.0 | tour | 10 s | proto | 0.457 | 0.471 | - | - | passed |
| 1 | C100k.0 | tour | 10 s | proto | 1.235 | 1.209 | - | - | passed |
| 1 | E31k.0 | tour | 60 s | proto | 0.177 | 0.183 | - | - | passed |
| 1 | C31k.0 | tour | 60 s | proto | 0.551 | 0.357 | 0.603 | 0.361 | FAILED |
| 1 | pla85900 | tour | 60 s | proto | 0.549 | 0.501 | - | - | passed |
| 1 | E100k.0 | tour | 60 s | proto | 0.257 | 0.235 | - | - | passed |
| 1 | C100k.0 | tour | 60 s | proto | 0.978 | 0.742 | 0.953 | 0.677 | FAILED |
| 2 | pcb3038 | tour | 1 s | linkern | 0.310 | 0.285 | 0.355 | - | passed |
| 2 | pcb3038 | tour | 1 s | fast-tsp | 0.310 | 0.178 | 0.355 | 0.190 | FAILED |
| 2 | fnl4461 | tour | 1 s | linkern | 0.240 | 0.231 | - | - | passed |
| 2 | fnl4461 | tour | 1 s | fast-tsp | 0.240 | 0.417 | - | - | passed |
| 2 | xmc10150 | tour | 1 s | linkern | 0.969 | 0.690 | 0.912 | 0.770 | FAILED |
| 2 | xmc10150 | tour | 1 s | fast-tsp | 0.969 | 0.641 | 0.912 | - | exempt |
| 2 | E10k.0 | tour | 1 s | linkern | 0.413 | 0.556 | - | - | passed |
| 2 | C10k.0 | tour | 1 s | linkern | 0.731 | 2.280 | - | - | passed |
| 2 | d18512 | tour | 1 s | linkern | 0.489 | 0.573 | - | - | passed |
| 2 | d18512 | tour | 1 s | fast-tsp | 0.489 | 1.630 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | linkern | 0.225 | 0.124 | 0.218 | 0.150 | passed on repeat |
| 2 | pcb3038 | tour | 10 s | fast-tsp | 0.225 | 0.052 | 0.218 | 0.100 | FAILED |
| 2 | fnl4461 | tour | 10 s | linkern | 0.088 | 0.106 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | fast-tsp | 0.088 | 0.105 | - | - | passed |
| 2 | xmc10150 | tour | 10 s | linkern | 0.493 | 0.384 | 0.428 | 0.391 | passed on repeat |
| 2 | xmc10150 | tour | 10 s | fast-tsp | 0.493 | 0.204 | 0.428 | - | exempt |
| 2 | E10k.0 | tour | 10 s | linkern | 0.224 | 0.255 | - | - | passed |
| 2 | C10k.0 | tour | 10 s | linkern | 0.532 | 1.380 | - | - | passed |
| 2 | d18512 | tour | 10 s | linkern | 0.180 | 0.193 | - | - | passed |
| 2 | d18512 | tour | 10 s | fast-tsp | 0.180 | 0.453 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | linkern | 0.041 | 0.061 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | fast-tsp | 0.041 | 0.005 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | linkern | 0.036 | 0.081 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | fast-tsp | 0.036 | 0.045 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | linkern | 0.271 | 0.306 | 0.201 | - | passed |
| 2 | xmc10150 | tour | 60 s | fast-tsp | 0.271 | 0.130 | 0.201 | - | exempt |
| 2 | E10k.0 | tour | 60 s | linkern | 0.102 | 0.140 | - | - | passed |
| 2 | C10k.0 | tour | 60 s | linkern | 0.262 | 1.156 | - | - | passed |
| 2 | d18512 | tour | 60 s | linkern | 0.083 | 0.118 | - | - | passed |
| 2 | d18512 | tour | 60 s | fast-tsp | 0.083 | 0.093 | - | - | passed |
| 2 | E31k.0 | tour | 10 s | linkern | 0.289 | 0.313 | - | - | passed |
| 2 | C31k.0 | tour | 10 s | linkern | 0.693 | 1.365 | 0.717 | - | passed |
| 2 | pla85900 | tour | 10 s | linkern | 0.836 | 0.357 | - | - | exempt |
| 2 | E100k.0 | tour | 10 s | linkern | 0.457 | 0.643 | - | - | passed |
| 2 | C100k.0 | tour | 10 s | linkern | 1.235 | 2.617 | - | - | passed |
| 2 | E31k.0 | tour | 60 s | linkern | 0.177 | 0.180 | - | - | passed |
| 2 | C31k.0 | tour | 60 s | linkern | 0.551 | 0.845 | 0.603 | - | passed |
| 2 | pla85900 | tour | 60 s | linkern | 0.549 | 0.222 | - | - | exempt |
| 2 | E100k.0 | tour | 60 s | linkern | 0.257 | 0.284 | - | - | passed |
| 2 | C100k.0 | tour | 60 s | linkern | 0.978 | 1.326 | 0.953 | - | passed |
| 3 | E10k.0 | fixed | 1 s | proto | 0.229 | 0.178 | - | - | passed |
| 3 | E10k.0 | start | 1 s | proto | 0.240 | 0.274 | - | - | passed |
| 3 | E10k.0 | free | 1 s | proto | 0.248 | 0.294 | - | - | passed |
| 3 | C10k.0 | fixed | 1 s | proto | 0.545 | 0.099 | 0.728 | 0.248 | FAILED |
| 3 | C10k.0 | start | 1 s | proto | 0.964 | 0.964 | - | - | passed |
| 3 | C10k.0 | free | 1 s | proto | 0.566 | 0.812 | - | - | passed |
| 3 | E10k.0 | fixed | 10 s | proto | 0.035 | 0.033 | - | - | passed |
| 3 | E10k.0 | start | 10 s | proto | 0.050 | 0.015 | - | - | passed |
| 3 | E10k.0 | free | 10 s | proto | 0.077 | 0.031 | - | - | passed |
| 3 | C10k.0 | fixed | 10 s | proto | 0.575 | 0.487 | - | - | passed |
| 3 | C10k.0 | start | 10 s | proto | 0.960 | 0.076 | 0.973 | 0.118 | FAILED |
| 3 | C10k.0 | free | 10 s | proto | 0.241 | 0.162 | - | - | passed |

Exemptions, points we trail by (negative: we lead): xmc10150 1 s against fast-tsp 0.328, xmc10150 10 s against fast-tsp 0.289, xmc10150 60 s against fast-tsp 0.141, pla85900 10 s against linkern 0.479, pla85900 60 s against linkern 0.327

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 10.

- Rule 1, no worse than the prototype: **FAILED**
- Rule 2, level with linkern and fast-tsp: **FAILED**
- Rule 3, path modes: **FAILED**

**Gate for coordinates: NOT PASSED**
