# Four changes to EAX, night of 2026-12-28

Ticket [06](../issues/06-eax-as-an-option.md). i5-10300H, one run at a time, `night.sh eax2` ([night.sh](../night.sh)), prototype on one core. Mean percent tour length against the old EAX (`old`) with its standard error, negative is shorter; in brackets: instances shorter / equal / longer. Nine instances per size, six at 30,000.

## Up to 10,000 cities

| Cities | Budget | `block2` | `keepall` | `twoopt` | `four` |
|---|---|---|---|---|---|
| 1,000 | 3 s | 0.000 (0/9/0) | -0.003 ± 0.003 (3/2/4) | +0.010 ± 0.007 (3/0/6) | +0.002 ± 0.006 (2/1/6) |
| 3,000 | 10 s | -0.004 ± 0.002 (6/3/0) | -0.001 ± 0.006 (6/1/2) | +0.064 ± 0.027 (0/0/9) | +0.142 ± 0.058 (0/0/9) |
| 3,000 | 30 s | -0.002 ± 0.001 (5/4/0) | -0.003 ± 0.002 (4/3/2) | +0.005 ± 0.004 (3/1/5) | +0.116 ± 0.053 (0/1/8) |
| 10,000 | 30 s | -0.012 ± 0.003 (6/3/0) | +0.057 ± 0.038 (4/1/4) | +0.449 ± 0.065 (0/0/9) | +1.427 ± 0.239 (0/0/9) |
| 10,000 | 100 s | -0.011 ± 0.003 (7/2/0) | +0.062 ± 0.034 (4/1/4) | +0.399 ± 0.091 (0/0/9) | +1.435 ± 0.251 (0/0/9) |

- **`block2`** was never longer: over all sizes, budgets and the three known instances 32 shorter, 25 equal, 0 longer. It also ends a little earlier. All its runs reached stage 2. On circuits it changes practically nothing.
- **`keepall`** takes so long that at 10,000 cities 3 to 4 of 9 runs never reach stage 2.
- **`twoopt`** needs too much time: 6 of 9 runs at 10,000 cities never reach stage 2. **`four`** never does there.

Known instances, median excess over the optimum or best known tour, three seeds:

| Instance | Budget | `old` | `block2` | `keepall` | `twoopt` | `four` |
|---|---|---|---|---|---|---|
| pcb3038 | 60 s | 0.000 | 0.000 | 0.000 | 0.000 | 0.000 |
| fnl4461 | 60 s | 0.012 | 0.000 | 0.001 | 0.014 | 0.550 |
| xmc10150 | 150 s | 0.021 | 0.007 | 0.007 | 0.021 | 1.938 |

## 30,000 cities, against the library on four cores

EAX on one core. Two instances per kind.

| Budget | Variant | All | Uniform | Clustered | Circuit |
|---|---|---|---|---|---|
| 100 s | `old` | +0.157 ± 0.076 (2 of 6 shorter) | +0.256 | +0.184 | +0.030 |
| 100 s | `grow` | +0.203 ± 0.078 (0 of 6) | +0.060 | +0.395 | +0.155 |
| 100 s | `growlist` | +0.240 ± 0.085 (0 of 6) | +0.048 | +0.494 | +0.176 |
| 300 s | `old` | +0.219 ± 0.089 (2 of 6) | +0.273 | +0.422 | -0.038 |
| 300 s | `grow` | -0.049 ± 0.021 (5 of 6) | -0.057 | -0.062 | -0.026 |
| 300 s | `growlist` | -0.052 ± 0.040 (5 of 6) | -0.052 | -0.065 | -0.039 |

- **Fewer tours (`grow`) were the point:** with too many, the old EAX never reached stage 2 at 30,000 cities.
- **`growlist`** makes the 67 first tours in 15 s instead of 56, and is done after 135 s on average instead of 187, with equally good tours.
- **Not measured:** `block2` with `grow` but without 2-opt starts. `large` (with 2-opt starts) is longer than the library at both budgets.
