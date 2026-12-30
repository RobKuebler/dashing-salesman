"""How long the steps before the kicks take on one core. About 1 minute.

usage: PYTHON first_steps.py   (PYTHON needs dashing-salesman from the branch start-timing, which prints the times and exits after the first local search)
"""
import fcntl
import os
import statistics
import subprocess
import sys

import numpy as np
from libraries import LOCKS, bench

STEPS = {"begin": "renumber", "greedy1": "spare tour", "graph": "graph for prices", "prices": "price rounds", "closest": "closest cities", "candidates": "candidates", "greedy2": "greedy tour", "local": "local search"}
CASES = [("pr1002", 0.2), ("pcb3038", 0.2), ("fnl4461", 0.2), ("fnl4461", 2), ("E10000", 1), ("C10000", 1), ("E10000", 10), ("E100000", 10), ("M1000", 1), ("M3000", 3)]


def child(name, budget):
    import dashing_salesman as ds

    if name[0] in "ECM" and name[1:].isdigit():
        random, n = np.random.default_rng(1), int(name[1:])
        xy = random.random((n, 2)) * 1e6
        if name[0] == "C":
            xy = xy[random.integers(n // 100, size=n)] + random.normal(size=(n, 2)) * 1e4
    else:
        xy = np.asarray(bench.load(name)[0], dtype=float)
    if name[0] == "M":
        instance = ds.Instance.from_matrix(np.hypot(*(xy[:, None] - xy[None]).transpose(2, 0, 1)))
    else:
        instance = ds.Instance.from_coordinates(xy, metric="rounded")
    instance.solve(budget, threads=1)


if len(sys.argv) > 1:
    child(sys.argv[1], float(sys.argv[2]))
else:
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    print("Milliseconds, median of 5 runs, one core. E uniform, C clustered, M a matrix\n\n| Instance | Time |", " | ".join(STEPS.values()), "| all | share of the time |\n|---|---|" + "---|" * (len(STEPS) + 2))
    for name, budget in CASES:
        runs = []
        for _ in range(5):
            done = subprocess.run(["taskset", "-c", "2", sys.executable, __file__, name, str(budget)], capture_output=True, text=True)
            times, last = {}, 0
            for line in done.stderr.splitlines():
                if line.startswith("PHASE "):
                    _, step, at = line.split()
                    times[step], last = float(at) - last, float(at)
            assert "local" in times, done.stderr[-500:]
            runs.append(times | {"all": last})
        middle = {step: statistics.median(run[step] for run in runs) for step in runs[0]}
        print(f"| {name} | {budget:g} s |", " | ".join(f"{1000 * middle[s]:.1f}" if s in middle else "-" for s in STEPS), f"| {1000 * middle['all']:.0f} | {100 * middle['all'] / budget:.0f}% |", flush=True)
