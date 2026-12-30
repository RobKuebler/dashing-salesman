# 2026-12-30: EAX on several cores in the library (ticket 11)

`night-11-12.sh`, i5-10300H, 11:10 to 15:51, nothing failed. The library of the branch `eax-cores` (`new`), with several threads combining tours from **1 ms** per city, against `main`. Percent in tour length, negative is shorter. Four threads unless the name says `two`. Names: `t11-<test>-<mode><cities>-<seconds>`; C is clustered, E uniform, G circuit on a grid, X twelve tiny clusters.

**Result:** shorter on normal instances and paths at every size, also with two threads. One of four cluster runs with 20,000 cities at 1 ms per city was about 1% longer (`X20000.1`); at 3 ms there was no such run. So the library uses **3 ms** per city. That needs no new runs: with 3 ms or more it runs the same code as measured here, and with less it does what `main` did.

The asymmetric matrices of ticket 12 ran in the same night; their numbers are in `docs/performance.md`.

## Clusters first, because they decide whether less than 3 ms per city is safe

**t11-clusters-tour10000-10**

| Way | against main | X against main | peak MB |
|---|---|---|---|
| main | - | - | 12 |
| new | -0.028 ± 0.004 (2 of 2) | -0.028 ± 0.004 | 29 |

**t11-clusters-tour10000-30**

| Way | against main | X against main | peak MB |
|---|---|---|---|
| main | - | - | 14 |
| new | -0.003 ± 0.001 (2 of 2) | -0.003 ± 0.001 | 64 |

**t11-clusters-tour20000-20**

| Way | against main | X against main | peak MB |
|---|---|---|---|
| main | - | - | 21 |
| new | +0.247 ± 0.272 (1 of 2) | +0.247 ± 0.272 | 35 |

**t11-clusters-tour20000-60**

| Way | against main | X against main | peak MB |
|---|---|---|---|
| main | - | - | 21 |
| new | -0.024 ± 0.001 (2 of 2) | -0.024 ± 0.001 | 72 |

## Round trips

**t11-round-tour10000-10**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 14 |
| new | -0.188 ± 0.040 (9 of 9) | -0.247 ± 0.112 | -0.162 ± 0.004 | -0.155 ± 0.060 | 29 |

**t11-round-tour10000-30**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.025 ± 0.006 (9 of 9) | -0.029 ± 0.014 | -0.016 ± 0.002 | -0.030 ± 0.011 | 64 |
| main | - | - | - | - | 14 |

**t11-round-tour10000-100**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 29 |
| new | -0.004 ± 0.003 (8 of 9) | -0.001 ± 0.001 | -0.002 ± 0.000 | -0.008 ± 0.009 | 80 |

**t11-round-tour20000-20**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 23 |
| new | -0.140 ± 0.033 (9 of 9) | -0.194 ± 0.089 | -0.152 ± 0.015 | -0.074 ± 0.036 | 36 |

**t11-round-tour20000-60**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.125 ± 0.028 (9 of 9) | -0.186 ± 0.078 | -0.099 ± 0.011 | -0.089 ± 0.026 | 74 |
| main | - | - | - | - | 25 |

**t11-round-tour20000-200**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 27 |
| new | -0.103 ± 0.018 (9 of 9) | -0.145 ± 0.040 | -0.097 ± 0.012 | -0.067 ± 0.022 | 152 |

**t11-round-tour31623-31**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 35 |
| new | -0.088 ± 0.031 (6 of 6) | -0.178 ± 0.022 | -0.013 ± 0.011 | -0.073 ± 0.012 | 34 |

**t11-round-tour31623-94**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 40 |
| new | -0.211 ± 0.070 (6 of 6) | -0.427 ± 0.068 | -0.095 ± 0.007 | -0.112 ± 0.004 | 67 |

**t11-round-tour31623-316**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 40 |
| new | -0.145 ± 0.051 (6 of 6) | -0.276 ± 0.109 | -0.073 ± 0.001 | -0.086 ± 0.035 | 162 |

## Two threads, because only four were measured

**t11-two-tour10000-10**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 14 |
| new | -0.142 ± 0.033 (3 of 3) | -0.202 | -0.136 | -0.089 | 19 |

**t11-two-tour10000-30**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.027 ± 0.007 (3 of 3) | -0.040 | -0.016 | -0.026 | 37 |
| main | - | - | - | - | 14 |

**t11-two-tour31623-31**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 34 |
| new | -0.033 ± 0.022 (2 of 3) | -0.035 | +0.006 | -0.070 | 36 |

**t11-two-tour31623-94**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.178 ± 0.115 (3 of 3) | -0.408 | -0.066 | -0.060 | 43 |
| main | - | - | - | - | 37 |

## Paths

**t11-paths-fixed10000-10**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 14 |
| new | -0.500 ± 0.188 (3 of 3) | -0.807 | -0.157 | -0.535 | 29 |

**t11-paths-fixed10000-30**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.021 ± 0.010 (3 of 3) | -0.041 | -0.017 | -0.006 | 66 |
| main | - | - | - | - | 14 |

**t11-paths-fixed20000-20**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 21 |
| new | -0.105 ± 0.033 (3 of 3) | -0.156 | -0.116 | -0.042 | 36 |

**t11-paths-fixed20000-60**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.214 ± 0.130 (3 of 3) | -0.473 | -0.099 | -0.069 | 73 |
| main | - | - | - | - | 22 |

**t11-paths-free10000-10**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 13 |
| new | -0.190 ± 0.054 (3 of 3) | -0.293 | -0.163 | -0.113 | 29 |

**t11-paths-free10000-30**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.026 ± 0.005 (3 of 3) | -0.034 | -0.030 | -0.016 | 65 |
| main | - | - | - | - | 14 |

**t11-paths-free20000-20**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| main | - | - | - | - | 22 |
| new | -0.114 ± 0.024 (3 of 3) | -0.084 | -0.161 | -0.098 | 37 |

**t11-paths-free20000-60**

| Way | against main | C against main | E against main | G against main | peak MB |
|---|---|---|---|---|---|
| new | -0.153 ± 0.038 (3 of 3) | -0.224 | -0.145 | -0.091 | 74 |
| main | - | - | - | - | 23 |
