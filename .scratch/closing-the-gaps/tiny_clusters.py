"""PROTOTYPE for ticket 15: do the ways find the best route between 12 clusters a millionth as wide as the map? About 7 minutes.

usage: PYTHON tiny_clusters.py   (PYTHON needs dashing-salesman from the branch all-cores-proto)

The maps are those of the test finds_the_best_route_between_clusters. Dynamic programming finds the best route.
"""
import fcntl
import os

import dashing_salesman as ds
from libraries import LOCKS


class Random:  # as in the tests
    def __init__(self, seed):
        self.state = seed

    def up_to(self, limit):
        mask = 2**64 - 1
        self.state = (self.state + 0x9E3779B97F4A7C15) & mask
        z = self.state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & mask
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & mask
        return limit * ((z ^ (z >> 31)) / mask)


held = [open(lock, "a") for lock in LOCKS]
for lock in held:
    fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
os.sched_setaffinity(0, range(4))
WAYS = [("today", 4), ("mix", 4), ("mix", 2), ("combine", 4), ("combine", 1)]
print("Runs that miss the best route (worst percent)\n\n| Instances | ms per city |", " | ".join(f"{way}, {t} threads" for way, t in WAYS), "|\n|---|---|" + "---|" * len(WAYS))
for name, cities, path, maps, steps, seeds in [
    ("600 cities, round trip", 600, False, 10, [0.5, 1, 2.8], 2),
    ("600 cities, path", 600, True, 5, [0.5, 1], 2),
    ("2,000 cities, round trip", 2000, False, 4, [0.5, 1], 2),
]:
    random = Random(1)
    problems = []
    for _ in range(maps):
        clusters = [[random.up_to(1e3), random.up_to(1e3)] for _ in range(12)]
        xy = [[x + random.up_to(1e-3) for x in clusters[city % 12]] for city in range(cities)]
        ends = dict(path=True, start=0) if path else {}
        optimum = ds.Instance.from_coordinates(clusters, **ends).solve(1).cost
        problems.append((ds.Instance.from_coordinates(xy, **ends), optimum))
    for step in steps:
        cells = []
        for way, threads in WAYS:
            os.environ["DS_WAY"] = "" if way == "today" else way
            excess = [100 * (problem.solve(step * cities / 1000, seed=seed, threads=threads).cost / optimum - 1) for problem, optimum in problems for seed in range(seeds)]
            missed = [e for e in excess if e > 0.1]
            cells.append(f"{len(missed)} of {len(excess)}" + (f" ({max(missed):.1f})" if missed else ""))
        print(f"| {name} | {step:g} |", " | ".join(cells), "|", flush=True)
