# Guide

The examples use `np`, `ds` and `xy` from the [first instance](index.md#a-first-instance).

## Coordinates or a matrix

Use **coordinates** if the cost is the straight-line distance in the plane. They need little memory. With enough time, `solve` [combines many tours](performance.md#combining-tours), for larger instances with coordinates than with a matrix. `metric` is `"euclidean"` (the default), `"rounded"` (to the nearest whole number, `EUC_2D` in TSPLIB) or `"rounded_up"` (`CEIL_2D`).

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

For up to 10,000 cities given as coordinates, a budget of at least 3 ms per city pays off, so 3 s for 1,000 cities. From there on, `solve` [combines many tours](solve/many-tours.md) instead of improving a single one. With several cores, some of them already do that from 0.4 ms per city on. The limits for matrices are [here](performance.md#combining-tours).

`threads` is the number of cores to use, by default all physical ones. **Pass `threads=1` if you run several `solve` calls at the same time.** Otherwise they take the cores away from each other. What the cores do is [here](performance.md#cores).

`seed` does not promise identical results, because the search depends on the clock.

See [how close it comes](performance.md#how-close-solve-comes).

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

A proof usually takes at most 10 s for symmetric instances of up to about 150 cities and asymmetric ones of up to about 80, often up to 100. That is no promise: of the public test instances in TSPLIB, pr76 (76 cities) took 30 s and p43 (43 cities) was not proven within 10 s.

### `lower_bound`

```python
bound = instance.lower_bound()
print(100 * (result.cost - bound) / bound)  # the gap in percent
```

It needs no tour and gives the same result on every run. ([How can we know that no tour is shorter?](solve/lower-bound.md)) Use it to judge how good a tour or path of a large instance is.

- **Time and memory** for coordinates, one core of a laptop (Intel i5-10300H): about 6 seconds per 100,000 cities. At 1 million cities, 76 to 93 seconds and 0.45 GB.
- It can take longer if the cities lie in clusters far apart. At 100,000 cities, that took up to 14 seconds.
- With a matrix, the time grows with the square of the number of cities, and asymmetric instances take longer. At 10,000 cities, a symmetric matrix took 3 to 5 seconds, an asymmetric one 12 to 17, and an asymmetric one that consists of distances plus a fixed cost for entering each city, such as unloading time, up to 36. It needs hardly any memory besides the matrix.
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

With `move="best"`, `swap` and `two_opt` check all possible changes in each step and carry out the one that gains the most. With `move="first"`, they carry out the first one they find that helps, which is much faster.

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

## Ctrl-C

Every method that searches can be stopped with Ctrl-C and then raises `KeyboardInterrupt`. The best tour or path found so far is lost. This only works from Python's main thread.
