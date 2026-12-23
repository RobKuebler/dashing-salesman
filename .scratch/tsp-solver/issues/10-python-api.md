# Design the Python API

Type: grilling
Status: resolved
Blocked by: 04, 05, 12
Map: ../map.md

## Question

What do users call, what do they pass, and what do they get back?

- Heuristic and exact solve, input types, endpoint modes, time budget, threads, seed.
- Result fields: tour, cost, lower bound, gap, proven-optimal flag.
- Validation and errors, tiny instances, interruption.

Raised by ticket 04:

- On Ctrl-C, raise `KeyboardInterrupt` and lose the incumbent, or return the incumbent?
- Borrow matrices (undefined behaviour if the caller changes the array during a solve) or always copy (double the memory)?
- Is Python 3.11 the right minimum version?

Raised by ticket 03:

- Does a large heuristic solve report a lower bound and gap by default, or only on request? It costs extra time, and the gap is not the distance from optimal.

Settled by ticket 05:

- Three metrics for coordinates: Euclidean (default), rounded to nearest, rounded up.
- `NaN`, infinite and negative costs raise an error.
- Matrices are held as `f64`, so other number types are always copied; the borrow question concerns `f64` input only.
- The docs must cover latitude and longitude, matrix memory, and what proven optimal means.
- Non-finite coordinates raise an error too.

Settled by ticket 12:

- Six named heuristics are public and separate from the default solve: nearest city, cheapest insertion, k-regret insertion, greedy edge matching, swap and 2-opt. Its answer lists their options and errors; their names and signatures are decided here.
- The default solve has no option for its starting tour.

Open, raised by ticket 12: can users pass their own tour to the default solve, to improve it?

Open, raised by ticket 05: is the matrix diagonal ignored during validation? `inf` or `NaN` there is a common idiom that would otherwise be rejected.

## Answer

Decided with the user on 2026-12-23. `tsp` stands for the package name, which is still open.

```python
inst = tsp.Instance.from_coordinates(xy, metric="euclidean", path=False, start=None, end=None)
inst = tsp.Instance.from_matrix(costs, path=False, start=None, end=None)
inst.symmetric

r = inst.solve(time_budget=10, seed=0)      # time_budget has no default
r.order, r.cost

e = inst.solve_exact(time_budget=None)
e.order, e.cost, e.lower_bound, e.gap_percent, e.proven_optimal

inst.lower_bound()

inst.nearest_city(initial_city=None)        # a city number, or "all"
inst.cheapest_insertion(initial_city=None)
inst.regret_insertion(k=2, initial_city=None)
inst.greedy_edge_matching()
inst.swap(order, move="best")               # or "first"
inst.two_opt(order, move="best")
```

**Input**

- **Call shape:** one `Instance` object with everything else as methods, so that arguments and matrix checks are not repeated for each call.
- **Input:** `Instance.from_coordinates(xy, metric="euclidean" | "rounded" | "rounded_up")` and `Instance.from_matrix(costs)`, accepting anything NumPy can turn into an array of the right shape. Cities are numbered 0 to n-1.
- **Endpoint modes:** set on the instance with `path=False`, `start=None`, `end=None`. `start` or `end` without `path=True` is an error. So is `end` without `start`; its message explains the workaround (pass the city as `start`, transpose an asymmetric matrix, reverse the result).
- **Symmetry:** detected. Two costs count as equal within a relative 1e-12, and one of them is then used for both directions. `inst.symmetric` shows the outcome; no override. The docs tell users with noisier matrices to average the matrix with its transpose.
- **Time budget:** required by `solve`, optional in `solve_exact` (no limit without it, except that an instance too large to branch on stops after the root and returns `proven_optimal=False`, ticket 16). In seconds, covers everything inside the call but not creating the instance. If it is too short for the starting tour, the solve finishes that tour, runs over and returns it.
- **Ctrl-C:** every method raises `KeyboardInterrupt` and the incumbent is lost. Works only from Python's main thread.
- **Matrices are always copied.** This departs from ticket 04, which recommended borrowing: an instance outlives a single call, so a later change to a borrowed array would bypass validation.
- **Python 3.11** is the minimum.
- **The matrix diagonal** is never read, so anything is allowed there.

**Results**

- **Two types:** `solve` and the named heuristics return `order` and `cost`. `solve_exact` adds `lower_bound`, `gap_percent` and `proven_optimal`. If the lower bound is 0, the gap is 0 for a cost of 0 and infinite otherwise.
- **`order`** is a NumPy array of city numbers, without the first city repeated at the end. Round trips begin at city 0, whatever the initial city was. On symmetric instances, round trips go to the lower-numbered neighbour of city 0 first, and paths with both ends free begin at the lower-numbered end.
- **`inst.lower_bound()`** is separate from `solve`: the solve's city prices come from a reduced set of edges, so a valid bound needs an extra pass over all pairs, and one bound serves several solves. The docs say that even an optimal tour typically shows a gap of 0.5 to 0.9%, on some instances more, and that the bound can be as low as half the optimum if the cities lie along a line or in a narrow strip. It takes no arguments, has no time budget and returns one number, rounded up for whole-number costs. About 0.4 s at 10,000 cities given as coordinates, 5 to 6 s at 100,000 and 70 s at 1 million (ticket 18).

**Options**

- **`seed`** only in `solve`, without promising identical results, because the search cools down by the clock. The Rust core keeps a mode with a fixed number of kicks for our own tests; it is not public.
- **`threads`** is an argument of `solve` only; the default is all physical cores ([ticket 19](19-several-cores.md)).
- **`initial_city`:** `None` means city 0, or the fixed start if there is one. `"all"` tries every city and keeps the best.
- **`move`:** `"best"` move per step, or the `"first"` improving one.

**Tiny instances**

- Up to 14 cities, `solve` uses dynamic programming (ticket 16) and returns within about 10 ms, without claiming optimality. Larger instances use the whole budget.
- 0 cities is an error. 1 city gives `[0]` at cost 0. A round trip of 2 cities counts both costs. With 2 or more cities, a path with `start == end` is an error.

**Errors:** only `ValueError` and `TypeError`, naming the exact problem, for example "cost from city 3 to city 7 is NaN". Costs so large that a tour's total would overflow are rejected too.

**Left out of version one:** passing a tour to `solve` or `solve_exact` (the search first accepts worse tours, so it could lose what was good about the given one; can be added later), progress callbacks, logging, custom city labels.

**Not tested:** the time the matrix copy takes, whether 1e-12 covers the noise in real matrices, and Ctrl-C.
