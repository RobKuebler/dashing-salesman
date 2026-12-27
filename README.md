# Dashing Salesman

A traveling salesman solver written in Rust and used from Python. It finds very good tours within a time budget, and can prove a tour optimal on small instances.

A tour is a round trip that visits every city once. A path visits every city once and does not return.

## Install

```bash
pip install dashing-salesman
```

It needs Python 3.11 or newer and NumPy. For Rust, run `cargo add dashing-salesman` (Rust 1.85 or newer).

## A first instance

An instance is a set of cities, the cost of travelling between each pair, and which ends of the trip are prescribed.

```python
import numpy as np
import dashing_salesman as ds

xy = 1000 * np.random.default_rng(0).random((200, 2))  # one row per city: x, y
instance = ds.Instance.from_coordinates(xy)

trip = instance.solve(time_budget=1)  # seconds
print(trip.cost)
print(trip.order)  # city numbers from 0; the first one is not repeated at the end
```

With up to 14 cities, `solve` returns at once. Otherwise it uses the whole time budget. If the budget is too short to build any tour, it takes longer.

For round trips with up to 100,000 cities given as coordinates, `solve` builds many different tours and combines them if there are at least 3 ms per city, for example 3 s for 1,000 cities. That usually comes much closer to the optimum than improving a single tour.

## Coordinates or a matrix

Use **coordinates** if the cost is the straight-line distance in the plane. They need little memory and are the only input for which `solve` uses several cores. `metric` is `"euclidean"` (the default), `"rounded"` (to the nearest whole number, `EUC_2D` in TSPLIB) or `"rounded_up"` (`CEIL_2D`).

Latitude and longitude are not coordinates in the plane. Project them first, or calculate a matrix.

Use a **matrix** for everything else: road distances, travel times, or any cost that you calculate yourself. `costs[a, b]` is the cost from city `a` to city `b`, and the diagonal is never read.

```python
costs = np.array(
    [
        [0, 2, 9, 4],
        [2, 0, 3, 8],
        [9, 3, 0, 5],
        [4, 8, 5, 0],
    ]
)
instance = ds.Instance.from_matrix(costs)
print(instance.symmetric)  # True
trip = instance.solve(time_budget=1)
print(trip.order, trip.cost)  # [0 1 2 3] 14.0
```

About matrices:

- **Asymmetric** matrices, where A to B may cost something else than B to A, are detected and need nothing special.
- **Missing connection:** enter a large finite cost, such as `1e9`. Infinity and `NaN` are rejected.
- **Noisy matrices** that are only nearly symmetric: average the matrix with its transpose, `(costs + costs.T) / 2`, if the difference means nothing to you.
- **Memory** grows with the square of the number of cities. The instance keeps its own copy of the matrix: 8 MB at 1,000 cities, 0.8 GB at 10,000, 3.2 GB at 20,000. On asymmetric instances, `solve` needs one more such copy.
- **Setup time** also grows with the square. With many thousands of cities, `solve` can overrun a short time budget. At 10,000 cities, an asymmetric `solve` with a budget of 10 s took 10.5 s on a laptop (Intel i5-10300H) and needed 0.8 GB besides the copy of the instance.

## Paths

```python
ds.Instance.from_coordinates(xy, path=True, start=0, end=5)  # fixed start and end
ds.Instance.from_coordinates(xy, path=True, start=0)         # fixed start, free end
ds.Instance.from_coordinates(xy, path=True)                  # both ends free
```

`from_matrix` takes the same arguments. There is no mode with only a fixed end. Pass that city as `start` and reverse the order in the result. If the matrix is asymmetric, also transpose it first.

## The methods

| Method | What you get |
|---|---|
| `solve(time_budget, seed=0, threads=None)` | a very good tour or path, without a proof. **Use this one.** |
| `solve_exact(time_budget=None)` | a tour or path with a lower bound, and often a proof that it is optimal |
| `lower_bound()` | a cost that no tour or path can beat |
| `nearest_city`, `cheapest_insertion`, `regret_insertion`, `greedy_edge_matching` | a tour or path built by one simple rule |
| `swap`, `two_opt` | a better version of an order you pass |

`solve`, the named heuristics, `swap` and `two_opt` return a trip with `order` and `cost`. Every method works on symmetric and asymmetric instances and on paths. Wrong input raises `ValueError` or `TypeError` with the exact problem.

A round trip begins at city 0. On symmetric instances it goes to the lower-numbered neighbour of city 0 first, and a path with both ends free begins at its lower-numbered end.

### `solve`

The default heuristic solve. It is tuned for 5,000 to 100,000 cities given as coordinates and works to about 1 million, without a speed target there. It takes matrices up to any size that fits in memory, and is tuned for up to 10,000 cities.

`seed` does not promise identical results, because the search depends on the clock.

How close it comes on one core of a laptop (Intel i5-10300H). Each number is how many percent a tour is above the shortest known one, or above the shortest that any run found, as the median of five seeds. The three numbers are for `solve`, [linkern](https://www.math.uwaterloo.ca/tsp/concorde.html) and [fast-tsp](https://pypi.org/project/fast-tsp/); a dash means not run.

| Instance | Cities | 1 s | 10 s | 60 s |
|---|---|---|---|---|
| pcb3038 (circuit board) | 3,038 | 0.31 / 0.29 / 0.18 | 0.23 / 0.12 / 0.05 | 0.04 / 0.06 / 0.01 |
| fnl4461 (map) | 4,461 | 0.24 / 0.23 / 0.42 | 0.09 / 0.11 / 0.11 | 0.04 / 0.08 / 0.05 |
| xmc10150 (integrated circuit) | 10,150 | 0.97 / 0.69 / 0.64 | 0.49 / 0.38 / 0.20 | 0.27 / 0.31 / 0.13 |
| E10k.0 (uniform) | 10,000 | 0.41 / 0.56 / - | 0.22 / 0.26 / - | 0.10 / 0.14 / - |
| C10k.0 (clustered) | 10,000 | 0.73 / 2.28 / - | 0.53 / 1.38 / - | 0.26 / 1.16 / - |
| d18512 (map) | 18,512 | 0.49 / 0.57 / 1.63 | 0.18 / 0.19 / 0.45 | 0.08 / 0.12 / 0.09 |
| pla85900 (circuit board) | 85,900 | | 0.84 / 0.36 / - | 0.55 / 0.22 / - |
| E100k.0 (uniform) | 100,000 | | 0.46 / 0.64 / - | 0.26 / 0.28 / - |
| C100k.0 (clustered) | 100,000 | | 1.24 / 2.62 / - | 0.98 / 1.33 / - |

On asymmetric matrices of 171 to 1,000 cities (ftv170, rbg443 and generated rtilt, disk, shop and super instances), the median was at most 0.23% above the best tour found at 1 s and 0.03% at 10 s. It was higher on a generated stacker crane instance with 1,000 cities: 0.70% at 1 s and 0.64% at 10 s (0.29% with ten other seeds).

### `solve_exact`

```python
instance = ds.Instance.from_coordinates(xy[:30], metric="rounded")
result = instance.solve_exact(time_budget=10)
print(result.cost, result.lower_bound, result.gap_percent, result.proven_optimal)
```

It searches until it has proven that no cheaper tour or path exists, or until the time budget runs out. In the second case you get the best one so far, a lower bound, and the gap between them in percent.

*Proven optimal* has two meanings:

- With whole-number costs, no cheaper tour or path exists.
- With fractional costs, none is cheaper by more than one billionth of the result's cost. The same holds if the result costs 2^53 or more.

It is for small instances, and it promises nothing about the time. Some small instances take far longer than others of their size. With very large instances it stops without a proof, even without a time budget.

A proof usually takes at most 10 s for symmetric instances of up to about 150 cities and asymmetric ones of up to about 80, often up to 100. That is no promise: pr76 (76 cities) took 30 s and p43 (43 cities) was not proven within 10 s.

### `lower_bound`

```python
bound = instance.lower_bound()
print(100 * (result.cost - bound) / bound)  # the gap in percent
```

It needs no tour and gives the same result on every run. Use it to judge how good a tour or path of a large instance is.

- **Time and memory** for coordinates, one core of a laptop (Intel i5-10300H): about 6 seconds per 100,000 cities. At 1 million cities, 76 to 93 seconds and 0.45 GB.
- It can take longer if the cities lie in clusters far apart. At 100,000 cities, that took up to 14 seconds.
- With a matrix, the time grows with the square of the number of cities, and asymmetric instances take longer. At 10,000 cities, a symmetric matrix took 3 to 5 seconds, an asymmetric one 12 to 17, and one with an added cost per city up to 36. It needs hardly any memory besides the matrix.
- **A gap is normal.** Even an optimal tour is typically 0.5 to 0.9% above the bound, on some instances more. If the cities lie along a line or in a long, narrow strip, the bound can be as low as half the optimum, a gap of 100%.
- **With a matrix, the bound can be far too low** if a few cities are much cheaper to reach than all others.

### Named heuristics, `swap` and `two_opt`

They are here for teaching and comparing. For good tours, use `solve`.

| Method | Rule |
|---|---|
| `nearest_city` | go to the nearest unvisited city; a fixed end comes last |
| `cheapest_insertion` | insert the city that makes the trip grow least, where it does so. Some call this *greedy insertion*. |
| `regret_insertion(k=2)` | insert the city whose k-th best position costs most compared to its best one |
| `greedy_edge_matching` | take the cheapest edge that still fits, until all cities are joined |
| `swap` | exchange two cities until no exchange helps |
| `two_opt` | reverse a stretch until no reversal helps |

```python
first_trip = instance.nearest_city(initial_city="all")  # try every initial city, keep the best
better = instance.two_opt(first_trip.order, move="best")  # or move="first"
print(first_trip.cost, better.cost)
```

Rough times on uniform coordinates, one core of a laptop (Intel i5-10300H):

| Method | 1,000 cities | 10,000 cities | 100,000 cities |
|---|---|---|---|
| `nearest_city` | 0.001 s | 0.09 s | |
| `cheapest_insertion` | 0.02 s | 3 s | |
| `regret_insertion` | 0.02 s | 2.5 s | |
| `greedy_edge_matching` | | | 0.3 s |

| Method, from the `nearest_city` tour | 500 cities, best / first | 1,000 cities, best / first |
|---|---|---|
| `two_opt` | 0.1 / 0.01 s | 0.9 / 0.05 s |
| `swap` | 0.1 / 0.01 s | 0.9 / 0.05 s |

An empty cell was not measured. `initial_city="all"` builds once per city, so it takes about that many times as long.

## Cores

For instances given as coordinates with at least 10,000 cities, round trips and paths alike, `solve` uses all physical cores by default, and at most one core per 1,000 cities. Round trips with up to 100,000 cities and at least 3 ms per city are the exception: there it combines many tours, on one core. Matrices, smaller instances and all other methods run on one core, whatever `threads` says.

More cores help modestly, on round trips and paths. On 100,000 uniform cities and on pla85900 with 10 s, 4 cores gave tours and paths 0.1 to 0.27% shorter than 1. On clustered instances with 10,000 cities they made no clear difference.

## Ctrl-C

Every method that searches can be stopped with Ctrl-C and then raises `KeyboardInterrupt`. The best tour or path found so far is lost. This only works from Python's main thread.

## Rust

```rust
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use dashing_salesman::{EndpointMode, Instance, Metric};

let cities = vec![[0.0, 0.0], [3.0, 4.0], [0.0, 4.0], [3.0, 0.0]];
let instance = Instance::from_coordinates(cities, Metric::Euclidean, EndpointMode::RoundTrip)?;
let trip = instance.solve(Duration::from_secs(1), 0, None, &AtomicBool::new(false))?;
assert_eq!(trip.order, [0, 2, 1, 3]);
assert_eq!(trip.cost, 14.0);
```

The methods are the same as in Python. A matrix is one `Vec<f64>`, row by row. Each method that searches takes a stop flag, which another thread can set to end the call. See [docs.rs](https://docs.rs/dashing-salesman).

## Where other solvers are better

- **[LKH](http://webhotel4.ruc.dk/~keld/research/LKH-3/)** finds shorter tours if it gets enough time.
- **[Concorde](https://www.math.uwaterloo.ca/tsp/concorde.html)** proves far larger symmetric instances optimal. `solve_exact` is no match for it.
- **linkern**, from Concorde, was ahead on pla85900 by 0.48 points at 10 s and 0.33 at 60 s, on xmc10150 by 0.28 at 1 s and 0.11 at 10 s, and on pcb3038 by 0.10 at 10 s.
- **[fast-tsp](https://pypi.org/project/fast-tsp/)** was ahead on xmc10150 by 0.33 points at 1 s, 0.29 at 10 s and 0.14 at 60 s, and on pcb3038 by 0.13 at 1 s, 0.17 at 10 s and 0.04 at 60 s.
- linkern also had smaller leads, of up to 0.03 points, on pcb3038 and fnl4461 at 1 s.

## Known limits

- **Clustered cities** can trap the search into visiting the clusters in a poor order, most of all with a fixed start. Another seed often does not help.
- **Matrices with random costs:** in tests of the prototype, at 10,000 cities a tour was still 10% above the lower bound after 60 s. This was not measured again.
- **No real road matrix** was measured.
- **Metrics:** only the three above. For any other, pass a matrix.
- **Not there:** time windows, several vehicles, passing a tour to `solve`, progress callbacks and city labels.

## Licence

MIT or Apache-2.0, at your choice.
