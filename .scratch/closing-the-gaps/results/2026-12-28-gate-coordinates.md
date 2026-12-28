# Gate check, coordinates, 2026-12-28 14:35

Measured in two goes on 2026-12-28: the first round from 08:22, then the run was stopped on request. The repeats followed from 14:35; runs already saved were not measured again, so the version and machine line below are those of the second go.

Version 1.0.0, wheel `dashing_salesman-1.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8413539aac9aa4dd). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at 1bf76d6.

**The machine was busy at the start:** load average 1.15

Prototype d1d3fbe, paths 9486fc7.

C10k: average over 12 instances, one seed each; after a miss, ten new seeds each.
C31k: average over 12 instances, one seed each; after a miss, ten new seeds each.
C100k: average over 12 instances, one seed each; after a miss, ten new seeds each.
G3k: average over 12 instances, one seed each; after a miss, ten new seeds each.
G10k: average over 12 instances, one seed each; after a miss, ten new seeds each.
The others:
Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pcb3038 | tour | 1 s | proto | 0.312 | 0.285 | 0.352 | - | exempt |
| 1 | fnl4461 | tour | 1 s | proto | 0.265 | 0.180 | - | - | passed |
| 1 | xmc10150 | tour | 1 s | proto | 0.824 | 0.828 | 0.904 | - | exempt |
| 1 | E10k.0 | tour | 1 s | proto | 0.371 | 0.390 | - | - | passed |
| 1 | d18512 | tour | 1 s | proto | 0.516 | 0.462 | - | - | passed |
| 1 | C10k | tour | 1 s | proto | 0.679 | 0.836 | - | - | passed |
| 1 | G3k | tour | 1 s | proto | 0.179 | 0.160 | - | - | passed |
| 1 | G10k | tour | 1 s | proto | 0.355 | 0.440 | - | - | passed |
| 1 | pcb3038 | tour | 10 s | proto | 0.183 | 0.083 | - | - | exempt |
| 1 | fnl4461 | tour | 10 s | proto | 0.095 | 0.093 | - | - | passed |
| 1 | xmc10150 | tour | 10 s | proto | 0.423 | 0.271 | - | - | exempt |
| 1 | E10k.0 | tour | 10 s | proto | 0.221 | 0.203 | - | - | passed |
| 1 | d18512 | tour | 10 s | proto | 0.179 | 0.157 | - | - | passed |
| 1 | C10k | tour | 10 s | proto | 0.316 | 0.349 | - | - | passed |
| 1 | G3k | tour | 10 s | proto | 0.034 | 0.092 | - | - | passed |
| 1 | G10k | tour | 10 s | proto | 0.096 | 0.088 | - | - | passed |
| 1 | pcb3038 | tour | 60 s | proto | 0.043 | 0.042 | - | - | exempt |
| 1 | fnl4461 | tour | 60 s | proto | 0.058 | 0.053 | - | - | passed |
| 1 | xmc10150 | tour | 60 s | proto | 0.194 | 0.141 | - | - | exempt |
| 1 | E10k.0 | tour | 60 s | proto | 0.107 | 0.084 | - | - | passed |
| 1 | d18512 | tour | 60 s | proto | 0.083 | 0.078 | - | - | passed |
| 1 | C10k | tour | 60 s | proto | 0.122 | 0.260 | - | - | passed |
| 1 | G3k | tour | 60 s | proto | 0.013 | 0.052 | - | - | passed |
| 1 | G10k | tour | 60 s | proto | 0.039 | 0.023 | - | - | passed |
| 1 | E31k.0 | tour | 10 s | proto | 0.290 | 0.270 | - | - | passed |
| 1 | pla85900 | tour | 10 s | proto | 0.794 | 0.907 | - | - | passed |
| 1 | E100k.0 | tour | 10 s | proto | 0.456 | 0.454 | - | - | passed |
| 1 | C31k | tour | 10 s | proto | 0.426 | 0.304 | 0.472 | 0.290 | FAILED |
| 1 | C100k | tour | 10 s | proto | 0.619 | 0.570 | - | - | passed |
| 1 | E31k.0 | tour | 60 s | proto | 0.180 | 0.176 | - | - | passed |
| 1 | pla85900 | tour | 60 s | proto | 0.554 | 0.492 | - | - | passed |
| 1 | E100k.0 | tour | 60 s | proto | 0.258 | 0.236 | - | - | passed |
| 1 | C31k | tour | 60 s | proto | 0.142 | 0.137 | - | - | passed |
| 1 | C100k | tour | 60 s | proto | 0.097 | 0.120 | - | - | passed |
| 2 | pcb3038 | tour | 1 s | linkern | 0.312 | 0.283 | 0.352 | - | passed |
| 2 | pcb3038 | tour | 1 s | fast-tsp | 0.312 | 0.163 | 0.352 | 0.194 | FAILED |
| 2 | fnl4461 | tour | 1 s | linkern | 0.265 | 0.231 | - | - | passed |
| 2 | fnl4461 | tour | 1 s | fast-tsp | 0.265 | 0.391 | - | - | passed |
| 2 | xmc10150 | tour | 1 s | linkern | 0.824 | 0.690 | 0.904 | 0.747 | FAILED |
| 2 | xmc10150 | tour | 1 s | fast-tsp | 0.824 | 0.641 | 0.904 | - | exempt |
| 2 | E10k.0 | tour | 1 s | linkern | 0.371 | 0.546 | - | - | passed |
| 2 | C10k.0 | tour | 1 s | linkern | 1.162 | 2.280 | - | - | passed |
| 2 | d18512 | tour | 1 s | linkern | 0.516 | 0.571 | - | - | passed |
| 2 | d18512 | tour | 1 s | fast-tsp | 0.516 | 1.563 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | linkern | 0.183 | 0.124 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | fast-tsp | 0.183 | 0.147 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | linkern | 0.095 | 0.106 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | fast-tsp | 0.095 | 0.084 | - | - | passed |
| 2 | xmc10150 | tour | 10 s | linkern | 0.423 | 0.380 | - | - | passed |
| 2 | xmc10150 | tour | 10 s | fast-tsp | 0.423 | 0.204 | - | - | exempt |
| 2 | E10k.0 | tour | 10 s | linkern | 0.221 | 0.246 | - | - | passed |
| 2 | C10k.0 | tour | 10 s | linkern | 0.525 | 1.378 | - | - | passed |
| 2 | d18512 | tour | 10 s | linkern | 0.179 | 0.191 | - | - | passed |
| 2 | d18512 | tour | 10 s | fast-tsp | 0.179 | 0.451 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | linkern | 0.043 | 0.061 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | fast-tsp | 0.043 | 0.048 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | linkern | 0.058 | 0.081 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | fast-tsp | 0.058 | 0.042 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | linkern | 0.194 | 0.306 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | fast-tsp | 0.194 | 0.137 | - | - | exempt |
| 2 | E10k.0 | tour | 60 s | linkern | 0.107 | 0.140 | - | - | passed |
| 2 | C10k.0 | tour | 60 s | linkern | 0.225 | 1.156 | - | - | passed |
| 2 | d18512 | tour | 60 s | linkern | 0.083 | 0.118 | - | - | passed |
| 2 | d18512 | tour | 60 s | fast-tsp | 0.083 | 0.103 | - | - | passed |
| 2 | E31k.0 | tour | 10 s | linkern | 0.290 | 0.304 | - | - | passed |
| 2 | C31k.0 | tour | 10 s | linkern | 0.715 | 1.358 | 0.769 | - | passed |
| 2 | pla85900 | tour | 10 s | linkern | 0.794 | 0.353 | - | - | exempt |
| 2 | E100k.0 | tour | 10 s | linkern | 0.456 | 0.626 | - | - | passed |
| 2 | C100k.0 | tour | 10 s | linkern | 1.420 | 2.576 | - | - | passed |
| 2 | E31k.0 | tour | 60 s | linkern | 0.180 | 0.179 | - | - | passed |
| 2 | C31k.0 | tour | 60 s | linkern | 0.523 | 0.839 | - | - | passed |
| 2 | pla85900 | tour | 60 s | linkern | 0.554 | 0.221 | - | - | exempt |
| 2 | E100k.0 | tour | 60 s | linkern | 0.258 | 0.281 | - | - | passed |
| 2 | C100k.0 | tour | 60 s | linkern | 0.894 | 1.315 | - | - | passed |
| 3 | E10k.0 | fixed | 1 s | proto | 0.154 | 0.145 | - | - | passed |
| 3 | E10k.0 | start | 1 s | proto | 0.231 | 0.266 | - | - | passed |
| 3 | E10k.0 | free | 1 s | proto | 0.244 | 0.301 | - | - | passed |
| 3 | C10k | fixed | 1 s | proto | 0.576 | 0.806 | - | - | passed |
| 3 | C10k | start | 1 s | proto | 0.653 | 0.510 | 0.523 | 0.530 | passed on repeat |
| 3 | C10k | free | 1 s | proto | 0.617 | 0.765 | - | - | passed |
| 3 | E10k.0 | fixed | 10 s | proto | 0.041 | 0.022 | - | - | passed |
| 3 | E10k.0 | start | 10 s | proto | 0.056 | 0.003 | - | - | passed |
| 3 | E10k.0 | free | 10 s | proto | 0.078 | 0.032 | - | - | passed |
| 3 | C10k | fixed | 10 s | proto | 0.086 | 0.303 | - | - | passed |
| 3 | C10k | start | 10 s | proto | 0.115 | 0.320 | - | - | passed |
| 3 | C10k | free | 10 s | proto | 0.021 | 0.220 | - | - | passed |

Exemptions, points we trail by (negative: we lead): pcb3038 1 s against proto 0.026, xmc10150 1 s against proto -0.004, xmc10150 1 s against fast-tsp 0.183, pcb3038 10 s against proto 0.100, xmc10150 10 s against proto 0.151, xmc10150 10 s against fast-tsp 0.218, pcb3038 60 s against proto 0.001, xmc10150 60 s against proto 0.053, xmc10150 60 s against fast-tsp 0.056, pla85900 10 s against linkern 0.441, pla85900 60 s against linkern 0.333

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 4.

- Rule 1, no worse than the prototype, clustered instances and circuits on average: **FAILED**
- Rule 2, level with linkern and fast-tsp: **FAILED**
- Rule 3, path modes: **PASSED**

**Gate for coordinates: NOT PASSED**
