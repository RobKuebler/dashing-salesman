# Tricks of round trips on paths and matrices, 2026-12-29

Ticket [09](../issues/09-bring-paths-and-asymmetric-on-par.md), [paths-night.sh](../paths-night.sh), prototype `8a1f0cf` on `gaps-t09-paths-asymmetric`. i5-10300H, one run at a time, one seed, 1,573 runs, no failures. Percent tour length against what the library does today (`base`), negative is shorter.

**It ran by day.** 76 runs of round trips on symmetric matrices started with a system load above 2.5 or took too long. All ways of these instances were repeated (89 runs), and after that no run was disturbed. The first results are in `gaps-night/paths09-before-repeats/`.

## What it shows

- **EAX for paths with coordinates:** from 3 ms per city on shorter in 113 of 126 comparisons and longer in 3, by at most 0.017%. At 1 ms per city: 25 of 27. That holds for every endpoint mode and from 1,000 to 10,000 cities.
- **Four cores for paths with 10,000 cities** gain nothing (-0.001% and +0.008%). EAX on one core beats them by 0.05 to 0.11% on average.
- **EAX for symmetric matrices with uniform or clustered cities:** shorter in 45 of 48 comparisons of round trips and paths, never longer.
- **EAX for random symmetric costs (`smat`):** 1.9 to 4.3% shorter at 1,000 cities, but 8 to 12% longer at 3,000. There the time ran out in the first stage in all 6 runs, long before the tours were alike. At 1,000 cities this never happened. Why it takes so much longer is not checked.
- **EAX for asymmetric instances with 1,000 cities:** pays off at 10 ms per city (round trips 25 of 33 shorter, paths 35 of 36). At 3 ms it is mixed (21 of 33 and 24 of 36), at 1 ms longer.
- **EAX for asymmetric instances with 3,000 cities:** not good enough. Random costs are 1.3 and 4.3% longer, `stilt` 0.3 and 0.4%. The time ran out in the first stage in 7 of 14 runs. Only one instance per kind.
- **Twice as many tours (`eax2`):** worse than `eax` on average, except for random costs with 1,000 cities.
- **Route kicks, aimed kicks, new numbers:** no gain that holds across budgets. The only exception are aimed kicks for `smat` with 1,000 cities (0.2 to 0.6%), where EAX gains 1.9 to 4.3%.

## EAX against today's library

Mean and median over all instances and endpoint modes of a row. "Random" are `smat` and `amat`.

| Instances | Cities | ms per city | Mean | Median | Shorter | Longer | Worst |
|---|---|---|---|---|---|---|---|
| Paths, coordinates | 1,000 | 1 | -0.086 | -0.068 | 25 of 27 | 1 | +0.034 |
| | 1,000 | 3 | -0.083 | -0.039 | 23 of 27 | 2 | +0.016 |
| | 1,000 | 10 | -0.036 | -0.008 | 19 of 27 | 0 | 0 |
| | 3,000 | 3 | -0.115 | -0.079 | 27 of 27 | 0 | -0.013 |
| | 3,000 | 10 | -0.057 | -0.039 | 27 of 27 | 0 | -0.008 |
| | 10,000 | 3 | -0.063 | -0.071 | 8 of 9 | 1 | +0.017 |
| | 10,000 | 10 | -0.069 | -0.084 | 9 of 9 | 0 | -0.019 |
| Round trips, symmetric matrix | 1,000 | 1 | -0.092 | -0.046 | 6 of 6 | 0 | -0.014 |
| | 1,000 | 3 | -0.040 | -0.017 | 5 of 6 | 0 | 0 |
| | 1,000 | 10 | -0.046 | -0.043 | 6 of 6 | 0 | -0.002 |
| | 3,000 | 3 | -0.318 | -0.141 | 6 of 6 | 0 | -0.029 |
| | 3,000 | 10 | -0.167 | -0.105 | 6 of 6 | 0 | -0.009 |
| Paths, symmetric matrix | 1,000 | 3 | -0.125 | -0.045 | 16 of 18 | 0 | 0 |
| Round trips, symmetric, random | 1,000 | 1 | -4.346 | -4.282 | 3 of 3 | 0 | -4.080 |
| | 1,000 | 3 | -3.334 | -3.445 | 3 of 3 | 0 | -2.948 |
| | 1,000 | 10 | -1.920 | -1.854 | 3 of 3 | 0 | -1.728 |
| | 3,000 | 3 | +8.147 | +8.247 | 0 of 3 | 3 | +8.382 |
| | 3,000 | 10 | +11.817 | +11.779 | 0 of 3 | 3 | +12.081 |
| Round trips, asymmetric | 1,000 | 1 | +0.039 | +0.026 | 7 of 30 | 22 | +0.665 |
| | 1,000 | 3 | -0.105 | -0.021 | 19 of 30 | 11 | +0.173 |
| | 1,000 | 10 | -0.106 | -0.020 | 22 of 30 | 3 | +0.052 |
| | 3,000 | 3 | +0.106 | +0.038 | 2 of 6 | 4 | +0.418 |
| | 3,000 | 10 | -0.028 | -0.014 | 5 of 6 | 1 | +0.446 |
| Round trips, asymmetric, random | 1,000 | 1 | +1.137 | +1.160 | 0 of 3 | 3 | +1.750 |
| | 1,000 | 3 | -0.121 | -0.128 | 2 of 3 | 1 | +0.410 |
| | 1,000 | 10 | -0.571 | -0.574 | 3 of 3 | 0 | -0.453 |
| | 3,000 | 3 | +1.326 | | 0 of 1 | 1 | |
| | 3,000 | 10 | +4.329 | | 0 of 1 | 1 | |
| Paths, asymmetric | 1,000 | 3 | -0.148 | -0.029 | 20 of 27 | 7 | +0.118 |
| | 1,000 | 10 | -0.195 | -0.069 | 26 of 27 | 1 | +0.063 |
| Paths, asymmetric, random | 1,000 | 3 | -0.046 | +0.011 | 4 of 9 | 5 | +0.412 |
| | 1,000 | 10 | -0.638 | -0.605 | 9 of 9 | 0 | -0.256 |

## The kicks and new numbers against today's library

All instances with 1,000 cities at 3 ms per city, without random costs. Other budgets look the same.

| Way | Round trips, symmetric matrix | Paths, symmetric matrix | Round trips, asymmetric | Paths, asymmetric |
|---|---|---|---|---|
| `route` | +0.011 (0 of 6) | -0.001 (8 of 18) | +0.013 (12 of 30) | +0.067 (7 of 27) |
| `aim` | -0.002 (4 of 6) | -0.025 (8 of 18) | -0.020 (17 of 30) | +0.013 (11 of 27) |
| `renumber` | +0.013 (2 of 6) | +0.031 (7 of 18) | +0.001 (12 of 30) | +0.076 (13 of 27) |

At 3,000 cities, `route` was 0.10 to 0.23% shorter on average for symmetric matrices, but only in half of the instances: the gain comes from single clustered ones, where EAX gains more.
