# 03: Create instances and solve up to 14 cities

**Spec:** [sections 3 and 4](../../tsp-solver/spec.md). Reasons: design tickets [05](../../tsp-solver/issues/05-distances.md), [10](../../tsp-solver/issues/10-python-api.md) and [16](../../tsp-solver/issues/16-exact-speed.md).

**What to build:** A user creates an `Instance` from coordinates or a matrix, in any endpoint mode, and gets the optimal order and its cost from `solve` for up to 14 cities. Wrong input is rejected with a message that names the exact problem. Rust offers the same `Instance` and methods, with errors as `Result`.

**Blocked by:** 01

**Status:** ready-for-agent

- [x] `from_coordinates` and `from_matrix` work as in section 3, with the three metrics, copied `f64` input and `inst.symmetric`.
- [x] Every rejected input listed under "Errors" raises `ValueError` or `TypeError` and names the problem, including the workaround for `end` without `start`. The `initial_city` and `order` checks come with tickets 04 and 05.
- [ ] Dynamic programming returns the best order, not only its cost, for symmetric and asymmetric instances in all four endpoint modes. `solve` returns within about 10 ms.
- [x] Results follow the promised order, and `cost` is recalculated from the final order and the original costs.
- [x] 1 city gives `[0]` at cost 0, and a round trip of 2 cities counts both costs.
- [x] `solve` requires `time_budget` and accepts `seed` and `threads`. Ctrl-C works as in ticket 01.
- [x] From 15 cities on, `solve` raises a clear temporary error. Tickets 07, 10, 17 and 19 remove it case by case.
- [x] Tests compare with brute force on tiny instances of every kind. They use fixed seeds, and one setting raises the number of instances for the long run before a release. Later tickets reuse this setup.
- [x] Tests cover all cities in one place, duplicates, cities on a line, ties and missing connections at 1e9.

## Comments

**2026-12-24.** Everything is built and tested, except that nobody has measured the 10 ms yet. That is why the box for dynamic programming is still open; the best order in every mode is tested. The measurement, to be run alone:

```bash
uv venv --python 3.11 --clear && uv pip install . numpy && uv run --no-project python - <<'EOF'
import time
import numpy as np
import dashing_salesman as ds

rng = np.random.default_rng(0)
modes = {"round trip": {}, "start and end": dict(path=True, start=3, end=2),
         "start": dict(path=True, start=3), "free ends": dict(path=True)}
for mode, ends in modes.items():
    for kind in ["euclidean", "rounded", "rounded_up", "symmetric", "asymmetric"]:
        times = []
        for _ in range(100):
            if kind in ("symmetric", "asymmetric"):
                costs = rng.random((14, 14))
                costs = costs + costs.T if kind == "symmetric" else costs
                instance = ds.Instance.from_matrix(costs, **ends)
            else:
                instance = ds.Instance.from_coordinates(1000 * rng.random((14, 2)), kind, **ends)
            start = time.perf_counter()
            instance.solve(time_budget=1)
            times.append(1000 * (time.perf_counter() - start))
        print(f"{mode:14} {kind:11} median {np.median(times):5.1f} ms, slowest {max(times):5.1f} ms")
EOF
```

**The long run before a release** raises the number of random instances (default 5 per kind, size and endpoint mode). 100 took 17 s here:

```bash
DASHING_SALESMAN_TEST_REPEATS=100 cargo test --locked
```

**Decisions the spec leaves open**

- **The result type** is called `Trip`, in Rust and Python, because it can be a tour or a path.
- **Endpoint mode in Rust** is an enum, `EndpointMode`. Wrong combinations of `path`, `start` and `end` therefore only exist in Python, and the binding checks them.
- **Rust methods take a stop flag** (`&AtomicBool`) and return `Error::Stopped` once it is set. All other errors are `Error::Invalid` with a message.
- **"A tour's total would overflow"** is tested as number of cities times largest cost. For coordinates, the diagonal of the box around all cities stands in for the largest cost.
- **The temporary error from 15 cities on** is a `ValueError`, since the spec allows only that and `TypeError`.
- **Ctrl-C test:** no public method runs long enough yet, so the test uses a private function, `_wait_for_ctrl_c`, which goes through the same code as `solve`. Remove it with the first method that runs long enough.
