# Performance and limits

## How close `solve` comes

The table shows how close it comes on one core of a laptop (Intel i5-10300H). Each number is how many percent a tour is above the shortest known one, or above the shortest that any run found, as the median of five seeds. The three numbers are for `solve`, [linkern](https://www.math.uwaterloo.ca/tsp/concorde.html) and [fast-tsp](https://pypi.org/project/fast-tsp/); a dash or an empty cell means not run. The instances are common public test instances.

| Instance | Cities | 1 s | 10 s | 60 s |
|---|---|---|---|---|
| pcb3038 (circuit board) | 3,038 | 0.31 / 0.29 / 0.18 | 0.00 / 0.12 / 0.05 | 0.00 / 0.06 / 0.01 |
| fnl4461 (map) | 4,461 | 0.24 / 0.23 / 0.42 | 0.09 / 0.11 / 0.11 | 0.00 / 0.08 / 0.05 |
| xmc10150 (integrated circuit) | 10,150 | 0.97 / 0.69 / 0.64 | 0.49 / 0.38 / 0.20 | 0.27 / 0.31 / 0.13 |
| E10k.0 (uniform) | 10,000 | 0.41 / 0.56 / - | 0.22 / 0.26 / - | 0.01 / 0.14 / - |
| C10k.0 (clustered) | 10,000 | 0.73 / 2.28 / - | 0.53 / 1.38 / - | 0.04 / 1.16 / - |
| d18512 (map) | 18,512 | 0.49 / 0.57 / 1.63 | 0.18 / 0.19 / 0.45 | 0.08 / 0.12 / 0.09 |
| pla85900 (circuit board) | 85,900 | | 0.84 / 0.36 / - | 0.55 / 0.22 / - |
| E100k.0 (uniform) | 100,000 | | 0.46 / 0.64 / - | 0.26 / 0.28 / - |
| C100k.0 (clustered) | 100,000 | | 1.24 / 2.62 / - | 0.98 / 1.33 / - |

On asymmetric matrices of 171 to 1,000 cities (the public instances ftv170 and rbg443, and generated ones of the types rtilt, disk, shop and super, which imitate practical problems such as reading a disk or scheduling jobs), the median was at most 0.25% above the best tour found at 1 s and 0.00% at 10 s. It was higher on a generated instance with 1,000 cities that imitates the trips of a crane: 0.75% at 1 s and 0.07% at 10 s (the same with ten other seeds).

## Small instances and short times

These are the instances and time limits of [fast-tsp's own comparison](https://fast-tsp.readthedocs.io/en/latest/comparisons.html), on the same laptop. Each number is how many percent a tour is above the optimum, as the median of five seeds. `solve` and fast-tsp ran on one core and on four. [OR-Tools](https://developers.google.com/optimization/routing) ran once with guided local search, because it takes no seed.

| Instance | Time | `solve`, 1 core | `solve`, 4 cores | fast-tsp, 1 core | fast-tsp, 4 cores | OR-Tools |
|---|---|---|---|---|---|---|
| berlin52 | 0.2 s | 0.00 | 0.00 | 0.00 | 0.00 | 4.77 |
| kroA200 | 0.2 s | 0.00 | 0.00 | 0.00 | 0.00 | 1.72 |
| pcb442 | 0.2 s | 0.01 | 0.00 | 0.00 | 0.00 | 13.49 |
| pr1002 | 0.2 s | 0.25 | 0.08 | 0.20 | **0.00** | 19.41 |
| pcb3038 | 0.2 s | 0.51 | 0.42 | 0.58 | **0.29** | no tour |
| fnl4461 | 0.2 s | 0.50 | **0.47** | 0.92 | 0.59 | no tour |
| pcb3038 | 2 s | 0.29 | **0.01** | 0.21 | 0.09 | 21.92 |
| fnl4461 | 2 s | 0.20 | **0.04** | 0.14 | 0.07 | 24.11 |
| pcb3038 | 10 s | **0.00** | **0.00** | 0.09 | 0.05 | 15.45 |
| fnl4461 | 10 s | 0.09 | **0.00** | 0.06 | 0.06 | 18.97 |

The four smaller instances are not listed for 2 and 10 s: `solve` and fast-tsp always found the optimum there, on one core and on four. Differences of a few hundredths can be luck with five seeds. On pr1002 at 0.2 s, even larger ones can: fast-tsp with four cores had 0.23 in an earlier batch. For `solve` with four cores, the last three instances at 0.2 s have ten runs.

## Combining tours

With enough time, `solve` builds many different tours and [combines them](solve/many-tours.md), for round trips and paths:

| Input | Up to | At least |
|---|---|---|
| Coordinates | 10,000 cities | 3 ms per city, for example 3 s for 1,000 cities |
| Symmetric matrix | 1,500 cities | 3 ms per city |
| Asymmetric matrix | 1,500 cities | 5 ms per city |

With coordinates and more than one core, this goes up to 31,623 cities, and all cores combine tours together. For up to 10,000 cities it also begins earlier, at 0.4 ms per city: then one core [kicks](solve/kicks.md) a single tour, the others combine, and the better result wins.

A round trip over an asymmetric matrix that is only symmetric costs in disguise, for example distances plus a service time per city, counts as symmetric.

On generated instances with 1,000 to 10,000 cities given as coordinates, the tours were on average 0.03 to 0.12% shorter than without it, and the paths 0.04 to 0.12%. For round trips with up to 100 cities there was no difference.

On matrices of 200 to 1,500 generated cities, the average tour was 0.01 to 0.2% shorter for symmetric matrices of uniform and clustered places, 0.1 to 5% for random symmetric costs, and 0.09 to 0.25% for asymmetric ones.

## Cores

`solve` uses all physical cores by default, for every kind of input. All other methods run on one core. What the cores do depends on the instance:

| Situation | What the cores do |
|---|---|
| Enough time to [combine tours](#combining-tours) | they combine them together |
| Less, but at least 0.4 ms per city, coordinates, up to 10,000 cities | one kicks a single tour, the others combine tours, and the better result wins |
| Otherwise, coordinates, at least 10,000 cities | each one searches a piece of the tour, with at most one core per 1,000 cities |
| Otherwise, everything else | each one searches on its own, and the best tour wins |

**If you run several `solve` calls at the same time,** one per core for example, pass `threads=1`. Otherwise they take the cores away from each other.

On small instances given as coordinates, more cores help most between 0.4 and 3 ms per city, where one kicks and the others combine. With 2,000 and 10,000 uniform cities, that gave tours and paths 0.05 to 0.23% shorter than four cores that only kick or search pieces. On clustered ones with 10,000 cities it was 0.6% on average, but single runs were up to 1.9% longer.

More cores help modestly on large instances, on round trips and paths. On 100,000 uniform cities and on pla85900 with 10 s, 4 cores gave tours and paths 0.1 to 0.27% shorter than 1.

On generated instances with 10,000 to 31,623 cities and 4 cores, combining tours together gave tours and paths that were on average 0.02 to 0.21% shorter at 3 ms per city than without it. With round trips at 10 ms per city it was 0.00 to 0.15%.

## Where other solvers are better

The leads are differences between the medians in the table, in percentage points. They were computed before rounding, so some differ by 0.01 from what the table gives.

- **[LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/)** finds shorter tours if it gets enough time.
- **[Concorde](https://www.math.uwaterloo.ca/tsp/concorde.html)** proves far larger symmetric instances optimal. `solve_exact` is no match for it.
- **linkern**, from Concorde, was ahead on pla85900 by 0.48 points at 10 s and 0.33 at 60 s, and on xmc10150 by 0.28 at 1 s and 0.11 at 10 s.
- **[fast-tsp](https://pypi.org/project/fast-tsp/)** was ahead on xmc10150 by 0.33 points at 1 s, 0.29 at 10 s and 0.14 at 60 s, and on pcb3038 by 0.13 at 1 s. With four cores each, it was ahead by 0.13 on pcb3038 and by 0.08 on pr1002, both at 0.2 s.
- linkern also had smaller leads, of up to 0.03 points, on pcb3038 and fnl4461 at 1 s.

## Known limits

- **Clustered cities** can trap the search into visiting the clusters in a poor order, most of all with a fixed start. Another seed often does not help.
- **Matrices with random costs:** in tests of an early version, at 10,000 cities a tour was still 10% above the lower bound after 60 s. This was not measured again.
- **No real road matrix** was measured.
- **Distances from coordinates:** only the three metrics in the [guide](guide.md#coordinates-or-a-matrix). For any other, pass a matrix.
- **Not there:** time windows, several vehicles, passing a tour to `solve`, progress callbacks and city labels.
