# Gate check, coordinates, 2026-12-25 05:03

Version 0.0.0, wheel `dashing_salesman-0.0.0-cp311-abi3-manylinux_2_35_x86_64.whl` (sha256 8a86a95231a636fc). Intel(R) Core(TM) i5-10300H CPU @ 2.50GHz, Linux 7.3.10-300.fc45.x86_64, core 2. Runner at f826ed5.

**The machine was busy at the start:** load average 1.67

Prototype d1d3fbe, paths 9486fc7.

Median excess in percent over five seeds; after a miss, over ten new ones.

| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |
|---|---|---|---|---|---|---|---|---|---|
| 1 | pcb3038 | tour | 1 s | proto | 0.312 | 0.285 | 0.346 | - | passed |
| 1 | fnl4461 | tour | 1 s | proto | 0.265 | 0.181 | - | - | passed |
| 1 | xmc10150 | tour | 1 s | proto | 0.962 | 0.810 | 0.812 | - | passed |
| 1 | E10k.0 | tour | 1 s | proto | 0.399 | 0.356 | - | - | passed |
| 1 | C10k.0 | tour | 1 s | proto | 0.967 | 0.696 | 1.229 | 0.578 | FAILED |
| 1 | d18512 | tour | 1 s | proto | 0.513 | 0.463 | - | - | passed |
| 1 | pcb3038 | tour | 10 s | proto | 0.182 | 0.086 | - | - | passed |
| 1 | fnl4461 | tour | 10 s | proto | 0.093 | 0.080 | - | - | passed |
| 1 | xmc10150 | tour | 10 s | proto | 0.504 | 0.275 | 0.440 | 0.299 | FAILED |
| 1 | E10k.0 | tour | 10 s | proto | 0.221 | 0.208 | - | - | passed |
| 1 | C10k.0 | tour | 10 s | proto | 0.686 | 0.853 | - | - | passed |
| 1 | d18512 | tour | 10 s | proto | 0.166 | 0.164 | - | - | passed |
| 1 | pcb3038 | tour | 60 s | proto | 0.017 | 0.036 | - | - | passed |
| 1 | fnl4461 | tour | 60 s | proto | 0.038 | 0.038 | - | - | passed |
| 1 | xmc10150 | tour | 60 s | proto | 0.194 | 0.109 | - | - | passed |
| 1 | E10k.0 | tour | 60 s | proto | 0.101 | 0.080 | - | - | passed |
| 1 | C10k.0 | tour | 60 s | proto | 0.443 | 0.255 | 0.435 | 0.293 | FAILED |
| 1 | d18512 | tour | 60 s | proto | 0.085 | 0.074 | - | - | passed |
| 1 | E31k.0 | tour | 10 s | proto | 0.292 | 0.264 | - | - | passed |
| 1 | C31k.0 | tour | 10 s | proto | 0.759 | 0.520 | 0.734 | 0.534 | FAILED |
| 1 | pla85900 | tour | 10 s | proto | 0.778 | 0.920 | - | - | passed |
| 1 | E100k.0 | tour | 10 s | proto | 0.452 | 0.448 | - | - | passed |
| 1 | C100k.0 | tour | 10 s | proto | 1.220 | 1.214 | - | - | passed |
| 1 | E31k.0 | tour | 60 s | proto | 0.171 | 0.177 | - | - | passed |
| 1 | C31k.0 | tour | 60 s | proto | 0.585 | 0.307 | 0.631 | 0.411 | FAILED |
| 1 | pla85900 | tour | 60 s | proto | 0.539 | 0.476 | - | - | passed |
| 1 | E100k.0 | tour | 60 s | proto | 0.261 | 0.242 | - | - | passed |
| 1 | C100k.0 | tour | 60 s | proto | 1.022 | 0.725 | 0.981 | 0.710 | FAILED |
| 2 | pcb3038 | tour | 1 s | linkern | 0.312 | 0.283 | 0.346 | - | passed |
| 2 | pcb3038 | tour | 1 s | fast-tsp | 0.312 | 0.178 | 0.346 | 0.176 | FAILED |
| 2 | fnl4461 | tour | 1 s | linkern | 0.265 | 0.231 | - | - | passed |
| 2 | fnl4461 | tour | 1 s | fast-tsp | 0.265 | 0.398 | - | - | passed |
| 2 | xmc10150 | tour | 1 s | linkern | 0.962 | 0.690 | 0.812 | 0.747 | passed on repeat |
| 2 | xmc10150 | tour | 1 s | fast-tsp | 0.962 | 0.638 | 0.812 | - | exempt |
| 2 | E10k.0 | tour | 1 s | linkern | 0.399 | 0.546 | - | - | passed |
| 2 | C10k.0 | tour | 1 s | linkern | 0.967 | 2.280 | 1.229 | - | passed |
| 2 | d18512 | tour | 1 s | linkern | 0.513 | 0.572 | - | - | passed |
| 2 | d18512 | tour | 1 s | fast-tsp | 0.513 | 1.598 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | linkern | 0.182 | 0.124 | - | - | passed |
| 2 | pcb3038 | tour | 10 s | fast-tsp | 0.182 | 0.121 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | linkern | 0.093 | 0.106 | - | - | passed |
| 2 | fnl4461 | tour | 10 s | fast-tsp | 0.093 | 0.077 | - | - | passed |
| 2 | xmc10150 | tour | 10 s | linkern | 0.504 | 0.380 | 0.440 | 0.389 | passed on repeat |
| 2 | xmc10150 | tour | 10 s | fast-tsp | 0.504 | 0.194 | 0.440 | - | exempt |
| 2 | E10k.0 | tour | 10 s | linkern | 0.221 | 0.246 | - | - | passed |
| 2 | C10k.0 | tour | 10 s | linkern | 0.686 | 1.378 | - | - | passed |
| 2 | d18512 | tour | 10 s | linkern | 0.166 | 0.195 | - | - | passed |
| 2 | d18512 | tour | 10 s | fast-tsp | 0.166 | 0.451 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | linkern | 0.017 | 0.061 | - | - | passed |
| 2 | pcb3038 | tour | 60 s | fast-tsp | 0.017 | 0.047 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | linkern | 0.038 | 0.081 | - | - | passed |
| 2 | fnl4461 | tour | 60 s | fast-tsp | 0.038 | 0.042 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | linkern | 0.194 | 0.306 | - | - | passed |
| 2 | xmc10150 | tour | 60 s | fast-tsp | 0.194 | 0.173 | - | - | exempt |
| 2 | E10k.0 | tour | 60 s | linkern | 0.101 | 0.140 | - | - | passed |
| 2 | C10k.0 | tour | 60 s | linkern | 0.443 | 1.156 | 0.435 | - | passed |
| 2 | d18512 | tour | 60 s | linkern | 0.085 | 0.118 | - | - | passed |
| 2 | d18512 | tour | 60 s | fast-tsp | 0.085 | 0.102 | - | - | passed |
| 2 | E31k.0 | tour | 10 s | linkern | 0.292 | 0.304 | - | - | passed |
| 2 | C31k.0 | tour | 10 s | linkern | 0.759 | 1.358 | 0.734 | - | passed |
| 2 | pla85900 | tour | 10 s | linkern | 0.778 | 0.353 | - | - | exempt |
| 2 | E100k.0 | tour | 10 s | linkern | 0.452 | 0.634 | - | - | passed |
| 2 | C100k.0 | tour | 10 s | linkern | 1.220 | 2.576 | - | - | passed |
| 2 | E31k.0 | tour | 60 s | linkern | 0.171 | 0.179 | - | - | passed |
| 2 | C31k.0 | tour | 60 s | linkern | 0.585 | 0.840 | 0.631 | - | passed |
| 2 | pla85900 | tour | 60 s | linkern | 0.539 | 0.221 | - | - | exempt |
| 2 | E100k.0 | tour | 60 s | linkern | 0.261 | 0.281 | - | - | passed |
| 2 | C100k.0 | tour | 60 s | linkern | 1.022 | 1.313 | 0.981 | - | passed |
| 3 | E10k.0 | fixed | 1 s | proto | 0.154 | 0.145 | - | - | passed |
| 3 | E10k.0 | start | 1 s | proto | 0.195 | 0.275 | - | - | passed |
| 3 | E10k.0 | free | 1 s | proto | 0.235 | 0.278 | - | - | passed |
| 3 | C10k.0 | fixed | 1 s | proto | 0.678 | 0.095 | 0.584 | 0.039 | FAILED |
| 3 | C10k.0 | start | 1 s | proto | 0.789 | 0.815 | - | - | passed |
| 3 | C10k.0 | free | 1 s | proto | 0.832 | 0.824 | - | - | passed |
| 3 | E10k.0 | fixed | 10 s | proto | 0.044 | 0.017 | - | - | passed |
| 3 | E10k.0 | start | 10 s | proto | 0.054 | 0.005 | - | - | passed |
| 3 | E10k.0 | free | 10 s | proto | 0.049 | 0.013 | - | - | passed |
| 3 | C10k.0 | fixed | 10 s | proto | 0.620 | 0.472 | 0.498 | 0.508 | passed on repeat |
| 3 | C10k.0 | start | 10 s | proto | 0.559 | 0.174 | 0.311 | 0.096 | FAILED |
| 3 | C10k.0 | free | 10 s | proto | 0.137 | 0.166 | - | - | passed |

Exemptions, points we trail by (negative: we lead): xmc10150 1 s against fast-tsp 0.324, xmc10150 10 s against fast-tsp 0.310, xmc10150 60 s against fast-tsp 0.021, pla85900 10 s against linkern 0.425, pla85900 60 s against linkern 0.318

Rule 4, cases (instance, mode, budget) repeated with ten new seeds: 11.

- Rule 1, no worse than the prototype: **FAILED**
- Rule 2, level with linkern and fast-tsp: **FAILED**
- Rule 3, path modes: **FAILED**

**Gate for coordinates: NOT PASSED**
