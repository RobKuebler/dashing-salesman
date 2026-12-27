# Gate check, coordinates, 2026-12-26 23:35

Version 1.0.0, wheel `dashing_salesman-1.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8413539aac9aa4dd). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at b67a925.

**The machine was busy at the start:** load average 1.25

Prototype d1d3fbe, paths 9486fc7.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pcb3038 | tour | 1 s | proto | 0.312 | 0.295 | 0.346 | - | passed |
| 1 | fnl4461 | tour | 1 s | proto | 0.265 | 0.180 | - | - | passed |
| 1 | xmc10150 | tour | 1 s | proto | 0.902 | 0.803 | 0.895 | - | passed |
| 1 | E10k.0 | tour | 1 s | proto | 0.371 | 0.361 | - | - | passed |
| 1 | C10k.0 | tour | 1 s | proto | 0.966 | 0.561 | 1.123 | 0.566 | FAILED |
| 1 | d18512 | tour | 1 s | proto | 0.504 | 0.463 | - | - | passed |
| 1 | pcb3038 | tour | 10 s | proto | 0.190 | 0.084 | 0.204 | 0.100 | FAILED |
| 1 | fnl4461 | tour | 10 s | proto | 0.102 | 0.090 | - | - | passed |
| 1 | xmc10150 | tour | 10 s | proto | 0.490 | 0.299 | 0.403 | 0.292 | FAILED |
| 1 | E10k.0 | tour | 10 s | proto | 0.218 | 0.200 | - | - | passed |
| 1 | C10k.0 | tour | 10 s | proto | 0.528 | 0.550 | - | - | passed |
| 1 | d18512 | tour | 10 s | proto | 0.174 | 0.151 | - | - | passed |
| 1 | pcb3038 | tour | 60 s | proto | 0.054 | 0.020 | - | - | passed |
| 1 | fnl4461 | tour | 60 s | proto | 0.036 | 0.039 | - | - | passed |
| 1 | xmc10150 | tour | 60 s | proto | 0.222 | 0.102 | 0.247 | 0.116 | FAILED |
| 1 | E10k.0 | tour | 60 s | proto | 0.104 | 0.085 | - | - | passed |
| 1 | C10k.0 | tour | 60 s | proto | 0.169 | 0.255 | - | - | passed |
| 1 | d18512 | tour | 60 s | proto | 0.088 | 0.068 | - | - | passed |
| 1 | E31k.0 | tour | 10 s | proto | 0.291 | 0.271 | - | - | passed |
| 1 | C31k.0 | tour | 10 s | proto | 0.720 | 0.482 | 0.770 | 0.533 | FAILED |
| 1 | pla85900 | tour | 10 s | proto | 0.819 | 0.946 | - | - | passed |
| 1 | E100k.0 | tour | 10 s | proto | 0.464 | 0.458 | - | - | passed |
| 1 | C100k.0 | tour | 10 s | proto | 1.228 | 1.220 | - | - | passed |
| 1 | E31k.0 | tour | 60 s | proto | 0.182 | 0.184 | - | - | passed |
| 1 | C31k.0 | tour | 60 s | proto | 0.516 | 0.362 | 0.533 | 0.398 | FAILED |
| 1 | pla85900 | tour | 60 s | proto | 0.532 | 0.477 | - | - | passed |
| 1 | E100k.0 | tour | 60 s | proto | 0.262 | 0.233 | - | - | passed |
| 1 | C100k.0 | tour | 60 s | proto | 0.837 | 0.720 | - | - | passed |
| 2 | pcb3038 | tour | 1 s | linkern | 0.312 | 0.283 | 0.346 | - | passed |
| 2 | pcb3038 | tour | 1 s | fast-tsp | 0.312 | 0.178 | 0.346 | 0.184 | FAILED |
| 2 | fnl4461 | tour | 1 s | linkern | 0.265 | 0.231 | - | - | passed |
| 2 | fnl4461 | tour | 1 s | fast-tsp | 0.265 | 0.391 | - | - | passed |
| 2 | xmc10150 | tour | 1 s | linkern | 0.902 | 0.690 | 0.895 | 0.747 | FAILED |
| 2 | xmc10150 | tour | 1 s | fast-tsp | 0.902 | 0.641 | 0.895 | - | exempt |
| 2 | E10k.0 | tour | 1 s | linkern | 0.371 | 0.549 | - | - | passed |
| 2 | C10k.0 | tour | 1 s | linkern | 0.966 | 2.280 | 1.123 | - | passed |
| 2 | d18512 | tour | 1 s | linkern | 0.504 | 0.571 | - | - | passed |
| 2 | d18512 | tour | 1 s | fast-tsp | 0.504 | 1.565 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | linkern | 0.190 | 0.124 | 0.204 | - | passed |
| 2 | pcb3038 | tour | 10 s | fast-tsp | 0.190 | 0.121 | 0.204 | - | passed |
| 2 | fnl4461 | tour | 10 s | linkern | 0.102 | 0.106 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | fast-tsp | 0.102 | 0.076 | - | - | passed |
| 2 | xmc10150 | tour | 10 s | linkern | 0.490 | 0.380 | 0.403 | 0.389 | passed on repeat |
| 2 | xmc10150 | tour | 10 s | fast-tsp | 0.490 | 0.204 | 0.403 | - | exempt |
| 2 | E10k.0 | tour | 10 s | linkern | 0.218 | 0.246 | - | - | passed |
| 2 | C10k.0 | tour | 10 s | linkern | 0.528 | 1.380 | - | - | passed |
| 2 | d18512 | tour | 10 s | linkern | 0.174 | 0.191 | - | - | passed |
| 2 | d18512 | tour | 10 s | fast-tsp | 0.174 | 0.451 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | linkern | 0.054 | 0.061 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | fast-tsp | 0.054 | 0.005 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | linkern | 0.036 | 0.081 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | fast-tsp | 0.036 | 0.039 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | linkern | 0.222 | 0.306 | 0.247 | - | passed |
| 2 | xmc10150 | tour | 60 s | fast-tsp | 0.222 | 0.116 | 0.247 | - | exempt |
| 2 | E10k.0 | tour | 60 s | linkern | 0.104 | 0.140 | - | - | passed |
| 2 | C10k.0 | tour | 60 s | linkern | 0.169 | 1.156 | - | - | passed |
| 2 | d18512 | tour | 60 s | linkern | 0.088 | 0.118 | - | - | passed |
| 2 | d18512 | tour | 60 s | fast-tsp | 0.088 | 0.094 | - | - | passed |
| 2 | E31k.0 | tour | 10 s | linkern | 0.291 | 0.304 | - | - | passed |
| 2 | C31k.0 | tour | 10 s | linkern | 0.720 | 1.358 | 0.770 | - | passed |
| 2 | pla85900 | tour | 10 s | linkern | 0.819 | 0.353 | - | - | exempt |
| 2 | E100k.0 | tour | 10 s | linkern | 0.464 | 0.628 | - | - | passed |
| 2 | C100k.0 | tour | 10 s | linkern | 1.228 | 2.580 | - | - | passed |
| 2 | E31k.0 | tour | 60 s | linkern | 0.182 | 0.179 | - | - | passed |
| 2 | C31k.0 | tour | 60 s | linkern | 0.516 | 0.842 | 0.533 | - | passed |
| 2 | pla85900 | tour | 60 s | linkern | 0.532 | 0.221 | - | - | exempt |
| 2 | E100k.0 | tour | 60 s | linkern | 0.262 | 0.282 | - | - | passed |
| 2 | C100k.0 | tour | 60 s | linkern | 0.837 | 1.320 | - | - | passed |
| 3 | E10k.0 | fixed | 1 s | proto | 0.168 | 0.161 | - | - | passed |
| 3 | E10k.0 | start | 1 s | proto | 0.187 | 0.281 | - | - | passed |
| 3 | E10k.0 | free | 1 s | proto | 0.200 | 0.278 | - | - | passed |
| 3 | C10k.0 | fixed | 1 s | proto | 1.038 | 0.390 | 1.045 | 0.375 | FAILED |
| 3 | C10k.0 | start | 1 s | proto | 0.699 | 0.934 | - | - | passed |
| 3 | C10k.0 | free | 1 s | proto | 0.987 | 0.830 | - | - | passed |
| 3 | E10k.0 | fixed | 10 s | proto | 0.052 | 0.031 | - | - | passed |
| 3 | E10k.0 | start | 10 s | proto | 0.055 | 0.003 | - | - | passed |
| 3 | E10k.0 | free | 10 s | proto | 0.046 | 0.014 | - | - | passed |
| 3 | C10k.0 | fixed | 10 s | proto | 0.678 | 0.829 | - | - | passed |
| 3 | C10k.0 | start | 10 s | proto | 0.394 | 0.047 | 0.551 | 0.052 | FAILED |
| 3 | C10k.0 | free | 10 s | proto | 0.317 | 0.181 | 0.364 | 0.194 | FAILED |

Exemptions, points we trail by (negative: we lead): xmc10150 1 s against fast-tsp 0.261, xmc10150 10 s against fast-tsp 0.285, xmc10150 60 s against fast-tsp 0.106, pla85900 10 s against linkern 0.465, pla85900 60 s against linkern 0.311

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 11.

- Rule 1, no worse than the prototype: **FAILED**
- Rule 2, level with linkern and fast-tsp: **FAILED**
- Rule 3, path modes: **FAILED**

**Gate for coordinates: NOT PASSED**
