"""Ticket 16: how much shorter tours get with the time that spreading the first steps over four cores would save at best. About 4 minutes.

usage: PYTHON extra_time.py   (PYTHON has dashing-salesman from main)

The saved time is the spare tour plus 3/4 of the graph, closest cities and candidates, from first_steps.py. The price rounds
take a fifth of all time, so the budget grows by saved / 0.8. Times of round trips are used for the paths too.
"""
import fcntl
import os
import statistics
import time

import dashing_salesman as ds
import numpy as np
from libraries import LOCKS, bench

# Instance, path, seconds, saved milliseconds, seeds
CASES = [("pr1002", False, 0.2, 4.9, 40), ("pcb3038", False, 0.2, 15.3, 40), ("fnl4461", False, 0.2, 23.2, 40), ("fnl4461", True, 0.2, 23.2, 40), ("E10000", False, 1, 54.9, 10), ("E10000", True, 1, 54.9, 10), ("C10000", False, 1, 54.8, 10), ("E100000", False, 10, 719, 4)]


def places(name):
    if name[0] not in "EC":
        return np.asarray(bench.load(name)[0], dtype=float)
    random, n = np.random.default_rng(1), int(name[1:])
    xy = random.random((n, 2)) * 1e6
    return xy if name[0] == "E" else xy[random.integers(n // 100, size=n)] + random.normal(size=(n, 2)) * 1e4


os.sched_setaffinity(0, range(4))
held = [open(lock, "a") for lock in LOCKS]
for lock in held:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
print(f"load before: {os.getloadavg()[0]:.2f}\n\n| Instance | Time | Extra time | Change of the length, mean ± standard error | Shorter in | Seeds | Longest over the budget |\n|---|---|---|---|---|---|---|")
for name, path, budget, saved, seeds in CASES:
    instance = ds.Instance.from_coordinates(places(name), metric="rounded", **(dict(path=True, start=0) if path else {}))
    extra, changes, over = saved / 800, [], 0
    for seed in range(1, seeds + 1):
        cost = {}
        for more in (0, extra) if seed % 2 else (extra, 0):
            begin = time.perf_counter()
            cost[more] = instance.solve(budget + more, seed=seed, threads=4).cost
            over = max(over, time.perf_counter() - begin - budget - more)
        changes.append(100 * (cost[extra] / cost[0] - 1))
    error = statistics.stdev(changes) / seeds**0.5
    print(f"| {name}{' path' if path else ''} | {budget:g} s | {1000 * extra:.0f} ms | {statistics.mean(changes):+.3f}% ± {error:.3f} | {sum(c < 0 for c in changes)} | {seeds} | {1000 * over:.0f} ms |", flush=True)
