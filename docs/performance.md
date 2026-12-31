# Performance and limits

## How close `solve` comes

These are common public test instances, on **four cores** of a laptop (Intel i5-10300H). Each number is how many percent a tour is above the shortest known one, as the median of three seeds. The four numbers are for `solve`, [fast-tsp](https://pypi.org/project/fast-tsp/), [linkern](https://www.math.uwaterloo.ca/tsp/concorde.html) and [LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/) 2.0.11. A dash means not run.

| Instance | Cities | 1 s | 10 s | 60 s |
|---|---|---|---|---|
| pcb3038 (circuit board) | 3,038 | **0.01** / 0.18 / 0.16 / 0.06 | **0.00** / 0.13 / 0.05 / 0.01 | 0.00 / 0.00 / 0.02 / 0.00 |
| fnl4461 (map) | 4,461 | 0.04 / 0.24 / 0.15 / 0.04 | 0.01 / 0.04 / 0.06 / **0.00** | 0.01 / 0.01 / 0.04 / **0.00** |
| xmc10150 (integrated circuit) | 10,150 | **0.16** / 0.42 / 0.66 / 9.34 | **0.02** / 0.18 / 0.33 / 0.09 | **0.01** / 0.12 / 0.23 / 0.02 |
| E10k.0 (uniform) | 10,000 | **0.14** / 0.53 / 0.44 / 10.54 | **0.02** / 0.13 / 0.17 / 0.08 | **0.01** / 0.06 / 0.08 / 0.02 |
| C10k.0 (clustered) | 10,000 | **0.14** / 6.98 / 2.12 / 39.31 | **0.05** / 0.60 / 1.33 / 0.28 | 0.04 / 0.57 / 1.09 / **0.03** |
| d18512 (map) | 18,512 | - | **0.06** / 0.27 / 0.20 / 0.15 | **0.01** / 0.08 / 0.11 / 0.06 |
| pla85900 (circuit board) | 85,900 | - | **0.13** / - / 0.34 / 1.79 | **0.09** / - / 0.20 / 0.26 |
| E100k.0 (uniform) | 100,000 | - | **0.35** / - / 0.67 / 1.23 | 0.31 / - / 0.28 / **0.21** |
| C100k.0 (clustered) | 100,000 | - | **0.63** / - / 2.58 / 6.68 | **0.52** / - / 1.30 / 1.10 |

linkern and LKH only use one core. To be fair, four copies with different seeds ran at the same time, and the best tour counts. LKH ran with settings for large instances, without its prices. With its default settings, it still had no tour after 25 s on any of the instances up to 18,512 cities except for pcb3038, where it was as good as with the others.

**Asymmetric matrices** were measured with an earlier version, on one core. On matrices of 171 to 1,000 cities (the public instances ftv170 and rbg443, and generated ones of the types rtilt, disk, shop and super, which imitate practical problems such as reading a disk or scheduling jobs), the median was at most 0.25% above the best tour found at 1 s and 0.00% at 10 s. It was higher on a generated instance with 1,000 cities that imitates the trips of a crane: 0.75% at 1 s and 0.07% at 10 s (the same with ten other seeds). On generated matrices of 500 to 3,000 cities, the current version was better than that one on average, at 0.3, 1 and 3 ms per city.

## Short times

These are instances and time limits of [fast-tsp's own comparison](https://fast-tsp.readthedocs.io/en/latest/comparisons.html), again on four cores, and as the median of five seeds. [OR-Tools](https://developers.google.com/optimization/routing) ran once on one core with guided local search, because it takes no seed.

| Instance | Time | `solve` | fast-tsp | OR-Tools |
|---|---|---|---|---|
| pr1002 | 0.2 s | **0.00** | 0.21 | 19.41 |
| pcb3038 | 0.2 s | **0.12** | 0.36 | no tour |
| fnl4461 | 0.2 s | **0.28** | 0.55 | no tour |
| pcb3038 | 2 s | **0.00** | 0.15 | 21.92 |
| fnl4461 | 2 s | **0.04** | 0.08 | 24.11 |
| pcb3038 | 10 s | **0.00** | 0.06 | 15.45 |
| fnl4461 | 10 s | **0.00** | 0.04 | 18.97 |

Differences of a few hundredths can be luck with so few seeds.

## Cores

`solve` uses all physical cores by default, for every kind of input. All other methods run on one core. **If you run several `solve` calls at the same time,** one per core for example, pass `threads=1`. Otherwise they take the cores away from each other. [What the cores do](solve/variants.md#several-cores) does not depend on the instance.

More cores help most if there is little time. These are the averages over seven generated instances with 1,000 to 10,000 cities, one seed each. "Excess" is how much longer the tours were:

| Time per city | Excess with 1 core instead of 4 | Excess of fast-tsp, both on 1 core |
|---|---|---|
| 0.1 ms | 0.25% | 1.59% |
| 0.3 ms | 0.06% | 1.49% |
| 1 ms | 0.02% | 0.33% |
| 3 ms | 0.01% | 0.11% |

Most of the lead over fast-tsp comes from clustered cities. On uniform ones it is much smaller.

## Where other solvers are better

- **[LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/)** was a bit ahead on fnl4461 at all times, and at 60 s on C10k.0 and E100k.0. Give it a lot of time, and it is hard to beat.
- **[Concorde](https://www.math.uwaterloo.ca/tsp/concorde.html)** proves far larger symmetric instances optimal. `solve_exact` is no match for it.
- **linkern**, from Concorde, was ahead by 0.03 points on E100k.0 at 60 s.
- **[fast-tsp](https://pypi.org/project/fast-tsp/)** was not ahead on any instance on this page. On generated instances with 1,000 to 10,000 cities, it was in 1 of 35 cases on four cores: 1,000 cities with 0.05 s.

## Known limits

- **Clustered cities** can trap the search into visiting the clusters in a poor order, most of all with a fixed start. Another seed often does not help.
- **Tiny clusters far apart with very little time:** with 0.05 ms per city, 7 of 20 such instances with 600 cities ended in a poor route between the clusters. With 0.2 ms on four cores, or 0.5 ms on one, none did.
- **About 1 million cities:** with less than 0.1 ms per city, the tours are up to 2% longer than those of the previous version. The first tour takes a large part of that time, before and after. The previous version then searched pieces of it on all cores, while this one makes more tours, combines them and kicks the whole tour.
- **Matrices with random costs:** in tests of an early version, at 10,000 cities a tour was still 10% above the lower bound after 60 s. This was not measured again.
- **No real road matrix** was measured.
- **Distances from coordinates:** only the three metrics in the [guide](guide.md#coordinates-or-a-matrix). For any other, pass a matrix.
- **Not there:** time windows, several vehicles, passing a tour to `solve`, progress callbacks and city labels.
