"""Ticket 16: tours with another share of the time for the price rounds, against today's 0.2. About 4 minutes.

usage: PYTHON price_share.py [SHARE ...]   (PYTHON has dashing-salesman from the branch fewer-price-rounds, which reads DS_SHARE)
"""
import fcntl
import os
import statistics
import sys

import dashing_salesman as ds
import numpy as np
from libraries import LOCKS, bench

SHARES = [0.2, *map(float, sys.argv[1:] or (0.15, 0.1, 0.07))]
# Instance, path, seconds, threads, seeds
CASES = [("pr1002", False, 0.2, 4, 30), ("pcb3038", False, 0.2, 4, 30), ("fnl4461", False, 0.2, 4, 30), ("fnl4461", True, 0.2, 4, 30), ("pcb3038", False, 0.2, 1, 20), ("fnl4461", False, 0.2, 1, 20), ("E10000", False, 1, 4, 8), ("E10000", True, 1, 4, 8), ("C10000", False, 1, 4, 8)]


def places(name, seed):
    if name[0] not in "EC":
        return np.asarray(bench.load(name)[0], dtype=float)
    # Another instance for each seed.
    random, n = np.random.default_rng(seed), int(name[1:])
    xy = random.random((n, 2)) * 1e6
    return xy if name[0] == "E" else xy[random.integers(n // 100, size=n)] + random.normal(size=(n, 2)) * 1e4


if __name__ == "__main__":
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    print(f"load before: {os.getloadavg()[0]:.2f}. Change of the length against a share of 0.2, mean ± standard error (shorter in)\n\n| Instance | Time | Threads | Seeds |", " | ".join(map(str, SHARES[1:])), "|\n|---|---|---|---|" + "---|" * (len(SHARES) - 1))
    for name, path, budget, threads, seeds in CASES:
        os.sched_setaffinity(0, range(threads))
        changes = {share: [] for share in SHARES[1:]}
        for seed in range(1, seeds + 1):
            instance = ds.Instance.from_coordinates(places(name, seed), metric="rounded", **(dict(path=True, start=0) if path else {}))
            cost, turn = {}, seed % len(SHARES)
            for share in SHARES[turn:] + SHARES[:turn]:
                os.environ["DS_SHARE"] = str(share)
                cost[share] = instance.solve(budget, seed=seed, threads=threads).cost
            for share in changes:
                changes[share].append(100 * (cost[share] / cost[0.2] - 1))
        cells = [f"{statistics.mean(c):+.3f} ± {statistics.stdev(c) / seeds**0.5:.3f} ({sum(x < 0 for x in c)})" for c in changes.values()]
        print(f"| {name}{' path' if path else ''} | {budget:g} s | {threads} | {seeds} |", " | ".join(cells), "|", flush=True)
