# 06: Greedy edge matching

**Spec:** [sections 4 and 10](../../tsp-solver/spec.md). Reasons: design ticket [12](../../tsp-solver/issues/12-named-heuristics.md).

**What to build:** A user calls `greedy_edge_matching` on any instance and gets the result of the exact rule. With coordinates it stays fast at 100,000 cities, because a k-d tree finds the next cheapest edge. Ticket 07 uses the same code as the start of `solve`.

**Blocked by:** 03

**Status:** resolved

- [x] The method always takes the cheapest edge that still fits, until one tour or path is left, for symmetric and asymmetric instances in all endpoint modes.
- [x] A fixed end gets only one edge, the two fixed ends are never joined too early, and no dummy city is used. Asymmetric instances give each city at most one edge in and one out.
- [x] The k-d tree finds the nearest cities, also per quadrant, and supports removing cities. It skips boxes that only touch the city's own x or y, as described in section 4.
- [x] Coordinates are never turned into a matrix, and the result is the same as for the matching matrix when no costs tie.
- [x] The k-d tree is tested against checking all pairs, including duplicates and cities on a line.
- [x] On symmetric round trips with whole-number costs, results match a corrected copy of the user's notebook function if there is one. Everything else is checked against a brute-force version of the rule on tiny instances.
- [x] The time for 100,000 uniform cities and for 50,000 cities on a line is noted under `## Comments`.

## Comments

**2026-12-24, times.** Release build on the laptop, called from Python, one core, no session, build or solver running (other programs used at most 0.2 cores):

| Instance | Median | Range | Runs |
|---|---|---|---|
| 100,000 uniform cities | 0.283 s | 0.275 to 0.322 s | 43 |
| 50,000 cities on a line | 0.068 s | 0.067 to 0.078 s | 100 |

To repeat them, one after the other with nothing else running:

```bash
uv venv --python 3.11 --clear && uv pip install . numpy && uv run --no-project python - <<'PY'
import time
import numpy as np
import dashing_salesman as ds

xy = 1000 * np.random.default_rng(0).random((100_000, 2))
instance = ds.Instance.from_coordinates(xy)
times = []
while len(times) < 3 or (sum(times) < 20 and len(times) < 100):
    start = time.perf_counter()
    instance.greedy_edge_matching()
    times.append(time.perf_counter() - start)
print(f"uniform: median {np.median(times):.3f} s, {min(times):.3f} to {max(times):.3f} s, {len(times)} runs")
PY
```

```bash
uv venv --python 3.11 --clear && uv pip install . numpy && uv run --no-project python - <<'PY'
import time
import numpy as np
import dashing_salesman as ds

x = 1000 * np.random.default_rng(0).random(50_000)
instance = ds.Instance.from_coordinates(np.column_stack([x, np.zeros(50_000)]))
times = []
while len(times) < 3 or (sum(times) < 20 and len(times) < 100):
    start = time.perf_counter()
    instance.greedy_edge_matching()
    times.append(time.perf_counter() - start)
print(f"line: median {np.median(times):.3f} s, {min(times):.3f} to {max(times):.3f} s, {len(times)} runs")
PY
```

**No notebook function:** the user's repository has nearest city, insertion, swap and 2-opt, but no greedy edge matching. So everything is checked against brute force: up to 6 cities by trying all orders, and 60 cities by checking that no cheaper edge that still fits was left out.

**Decisions the spec leaves open**

- **Ties:** any of several equally cheap edges may come first. Coordinates and their matrix can therefore give different trips when costs tie, and both follow the rule.
- **The k-d tree compares squared distances.** Every metric only rounds the root of that number, so the nearest cities are also the cheapest in every metric. Ties within a metric are broken by the real distance.
- **Cities with the same x or y** belong to the upper quadrant, so every other city is in exactly one.
- **Matrices** look up 8 edges per city by going through its row, and twice as many each time they run out. No list of all edges is ever kept.
