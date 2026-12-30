# 16: The first steps on several cores

**Question:** Everything up to the end of the first local search runs on one core. Which of these steps are worth spreading over the cores?

**Blocked by:** nothing

**Status:** resolved

- [x] Measure how long each step takes.
- [x] Check how much shorter tours get with the time that could be saved.
- [x] The user decides (2026-12-30): drop idea 2, test idea 1.
- [x] Test fewer price rounds.

## Measured, 2026-12-30

[first_steps.py](../first_steps.py) with the branch `start-timing`, which only adds timestamps. i5-10300H, one core, median of 5 runs, milliseconds. E uniform, C clustered, M a symmetric matrix.

| Instance | Time | Renumber | Spare tour | Graph for prices | Price rounds | Closest cities | Candidates | Greedy tour | Local search | All | Share of the time |
|---|---|---|---|---|---|---|---|---|---|---|---|
| pr1002 | 0.2 s | 0.3 | 1.6 | 1.8 | 36.6 | 0.6 | 2.0 | 0.5 | 1.1 | 45 | 22% |
| pcb3038 | 0.2 s | 0.6 | 4.6 | 5.7 | 31.2 | 2.1 | 6.4 | 1.7 | 2.7 | 55 | 28% |
| fnl4461 | 0.2 s | 0.8 | 7.4 | 8.6 | 27.0 | 2.9 | 9.6 | 2.7 | 4.2 | 63 | 32% |
| fnl4461 | 2 s | 0.8 | 7.4 | 8.6 | 167.0 | 3.0 | 9.6 | 2.6 | 3.7 | 202 | 10% |
| E10000 | 1 s | 1.7 | 17.8 | 19.8 | 170.1 | 7.9 | 21.7 | 6.3 | 10.6 | 256 | 26% |
| C10000 | 1 s | 1.6 | 18.3 | 19.6 | 169.7 | 7.7 | 21.7 | 6.5 | 13.8 | 259 | 26% |
| E10000 | 10 s | 1.7 | 17.7 | 19.7 | 435.1 | 7.9 | 21.7 | 6.3 | 10.0 | 520 | 5% |
| E100000 | 10 s | 16.8 | 297.4 | 217.9 | 1624.6 | 107.1 | 237.6 | 86.9 | 127.4 | 2719 | 27% |
| M1000 | 1 s | 0.1 | 6.6 | - | - | - | 16.1 | - | 1.6 | 24 | 2% |
| M3000 | 3 s | 0.1 | 52.6 | - | - | - | 136.2 | - | 5.5 | 195 | 6% |

- **The price rounds take 43 to 84%** of the first steps with coordinates. Each round needs the prices of the one before, so they cannot simply be shared out. Up to 100 rounds run, in at most a fifth of the time (graph included).
- **The spare tour** is only for the case that the time runs out. Nothing waits for it, so another core could build it meanwhile.
- **Graph, closest cities and candidates** go city by city, so they can be shared out.

## Ideas, nothing measured

1. **Fewer price rounds when time is short.** Only a constant, helps on one core too. May cost quality.
2. **Spare tour on another core, and the city-by-city steps on all of them.** Estimate with perfect sharing: 23 of 63 ms on fnl4461 at 0.2 s, so about 17% more time for kicks. On E100000 at 10 s about 0.7 of 2.7 s, 10% more.

## What idea 2 could gain at best, 2026-12-30

[extra_time.py](../extra_time.py): the library of `main` against itself with the extra time that perfect sharing over four cores would free up. Four threads, same seeds on both sides. Negative is shorter.

| Instance | Time | Extra time | Change of the length, mean ± standard error | Shorter in |
|---|---|---|---|---|
| pr1002 | 0.2 s | 6 ms | +0.003% ± 0.018 | 12 of 40 |
| pcb3038 | 0.2 s | 19 ms | -0.006% ± 0.024 | 20 of 40 |
| fnl4461 | 0.2 s | 29 ms | -0.104% ± 0.013 | 35 of 40 |
| fnl4461 path | 0.2 s | 29 ms | -0.065% ± 0.012 | 35 of 40 |
| E10000 | 1 s | 69 ms | -0.025% ± 0.016 | 7 of 10 |
| E10000 path | 1 s | 69 ms | -0.021% ± 0.018 | 6 of 10 |
| C10000 | 1 s | 68 ms | +0.249% ± 0.179 | 4 of 10 |
| E100000 | 10 s | 899 ms | -0.006% ± 0.010 | 2 of 4 |

- **Only fnl4461 at 0.2 s gains clearly,** up to 0.1%. Everywhere else the change is within the noise.
- **pcb3038 at 0.2 s gains nothing,** and that is where fast-tsp leads.
- **Recommendation:** do not build idea 2. Try idea 1, fewer price rounds when time is short.

## Fewer price rounds, 2026-12-30

[price_share.py](../price_share.py) with the local branch `fewer-price-rounds`, where the share of the time for the prices can be set. Today it is 0.2. Change of the length in percent, mean ± standard error over seeds (in brackets: how many were shorter). E and C have another instance for each seed.

| Instance | Time | Threads | Seeds | 0.15 | 0.1 | 0.07 |
|---|---|---|---|---|---|---|
| pr1002 | 0.2 s | 4 | 30 | +0.133 ± 0.038 (8) | +0.084 ± 0.031 (9) | +0.105 ± 0.020 (4) |
| pcb3038 | 0.2 s | 4 | 30 | -0.071 ± 0.021 (21) | -0.019 ± 0.026 (19) | +0.192 ± 0.023 (2) |
| fnl4461 | 0.2 s | 4 | 30 | +0.076 ± 0.014 (4) | +0.164 ± 0.010 (0) | +0.143 ± 0.011 (1) |
| fnl4461 path | 0.2 s | 4 | 30 | +0.040 ± 0.011 (9) | +0.058 ± 0.007 (2) | +0.043 ± 0.008 (5) |
| pcb3038 | 0.2 s | 1 | 20 | -0.011 ± 0.040 (11) | -0.042 ± 0.037 (15) | +0.294 ± 0.025 (0) |
| fnl4461 | 0.2 s | 1 | 20 | +0.057 ± 0.024 (7) | +0.180 ± 0.026 (2) | +0.175 ± 0.016 (0) |
| E10000 | 1 s | 4 | 8 | +0.006 ± 0.019 (4) | +0.050 ± 0.017 (1) | +0.116 ± 0.016 (0) |
| E10000 path | 1 s | 4 | 8 | +0.011 ± 0.022 (3) | +0.047 ± 0.025 (2) | +0.128 ± 0.030 (1) |
| C10000 | 1 s | 4 | 8 | +0.092 ± 0.173 (4) | -0.202 ± 0.109 (7) | +0.109 ± 0.181 (4) |

**Answer: neither idea goes into the library.** Good prices are worth their time. A smaller share only helps pcb3038 with 0.15 and perhaps clusters with 0.1, and makes pr1002, fnl4461 and its paths longer. Not tested: longer time limits, matrices (they have no price rounds).

## More price rounds, 2026-12-30

The same with `price_share.py 0.25 0.3`.

| Instance | Time | Threads | Seeds | 0.25 | 0.3 |
|---|---|---|---|---|---|
| pr1002 | 0.2 s | 4 | 30 | -0.007 ± 0.010 (8) | +0.001 ± 0.008 (6) |
| pcb3038 | 0.2 s | 4 | 30 | +0.030 ± 0.019 (11) | +0.028 ± 0.018 (16) |
| fnl4461 | 0.2 s | 4 | 30 | -0.048 ± 0.014 (21) | -0.046 ± 0.014 (21) |
| fnl4461 path | 0.2 s | 4 | 30 | -0.040 ± 0.017 (23) | -0.057 ± 0.015 (22) |
| pcb3038 | 0.2 s | 1 | 20 | +0.030 ± 0.037 (9) | -0.026 ± 0.027 (11) |
| fnl4461 | 0.2 s | 1 | 20 | -0.069 ± 0.019 (15) | +0.011 ± 0.024 (9) |
| E10000 | 1 s | 4 | 8 | -0.025 ± 0.024 (5) | -0.024 ± 0.025 (5) |
| E10000 path | 1 s | 4 | 8 | +0.014 ± 0.024 (4) | +0.018 ± 0.021 (2) |
| C10000 | 1 s | 4 | 8 | -0.029 ± 0.139 (5) | -0.297 ± 0.183 (5) |

**The share stays at 0.2.** Only fnl4461 gains clearly, about 0.05%. Everything else is within the noise.
