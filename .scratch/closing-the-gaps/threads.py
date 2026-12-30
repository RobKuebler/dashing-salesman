"""Ticket 14: solve with four threads against one, on matrices and paths below 10,000 cities. About 6 minutes.

usage: PYTHON threads.py RESULTS.jsonl   (PYTHON needs dashing-salesman and numpy; takes the locks of libraries.py)
"""

import fcntl
import json
import os
import statistics
import sys

import dashing_salesman as ds
import numpy as np
from libraries import LOCKS

# Cities and seconds: the shorter time only kicks, the longer one combines tours. 3,000 cities as a matrix always kick.
RUNS = [(20, 0.02), (20, 0.2), (200, 0.2), (200, 1), (1000, 1), (1000, 5), (3000, 3)]
KINDS = {"coordinates, path": ("xy", True), "symmetric": ("symmetric", False), "symmetric, path": ("symmetric", True), "asymmetric": ("asymmetric", False), "asymmetric, path": ("asymmetric", True)}


def instance(kind, cities, seed):
    data, path = KINDS[kind]
    random = np.random.default_rng([cities, seed])
    xy = random.random((cities, 2)) * 1e6
    if seed % 2:  # every other one is clustered
        xy = random.random((10, 2))[random.integers(10, size=cities)] * 1e6 + random.normal(size=(cities, 2)) * 1e4
    ends = dict(path=True, start=0) if path else {}
    if data == "xy":
        return ds.Instance.from_coordinates(xy, **ends)
    matrix = np.hypot(*(xy[:, None] - xy[None]).transpose(2, 0, 1))
    if data == "asymmetric":  # detours of up to 20%, each direction on its own, as in matrices.py
        matrix *= 1 + 0.2 * random.random(matrix.shape)
    np.fill_diagonal(matrix, 0)
    return ds.Instance.from_matrix(matrix, **ends)


held = [open(lock, "a") for lock in LOCKS]
for lock in held:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
print("Percent that four threads are longer than one: median (worst), and on how many instances shorter, equal, longer\n\n| Kind |", " | ".join(f"{n}, {s:g} s" for n, s in RUNS), "|\n|---|" + "---|" * len(RUNS))
for kind in KINDS:
    cells = []
    for cities, budget in RUNS:
        changes = []
        for seed in range(4):
            one = instance(kind, cities, seed)
            cost = {}
            for threads in [1, 4] if seed % 4 < 2 else [4, 1]:
                os.sched_setaffinity(0, range(4) if threads == 4 else {2})
                cost[threads] = one.solve(budget, seed=seed, threads=threads).cost
            changes.append(100 * (cost[4] / cost[1] - 1))
            with open(sys.argv[1], "a") as results:
                print(json.dumps(dict(kind=kind, cities=cities, budget=budget, seed=seed, cost=cost, load=os.getloadavg()[0])), file=results)
        signs = [sum(c < -1e-7 for c in changes), sum(abs(c) <= 1e-7 for c in changes), sum(c > 1e-7 for c in changes)]
        cells.append(f"{statistics.median(changes):+.3f} ({max(changes):+.3f}) {'/'.join(map(str, signs))}")
    print(f"| {kind} | {' | '.join(cells)} |", flush=True)
