"""PROTOTYPE for ticket 15: ways to use four cores below 3 ms per city. About 40 minutes.

usage: PYTHON ways.py run RESULTS.jsonl | report RESULTS.jsonl   (goes on after a stop)

PYTHON needs dashing-salesman from the branch all-cores-proto, where DS_WAY picks the way.
"""
import fcntl
import json
import os
import statistics
import subprocess
import sys
import time

import numpy as np
from libraries import LOCKS, OPTIMA, bench

WAYS = ["today", "share10", "share100", "pieces", "mix", "combine"]
E, C, X = ([f"{kind}{n}.{seed}" for n in sizes for seed in (1, 2)] for kind, sizes in (("E", (2000, 5000)), ("C", (2000, 5000)), ("X", (600, 2000))))
GROUPS = {  # instances, seconds or milliseconds per city, seeds
    "TSPLIB": (["pr1002", "pcb3038", "fnl4461"], [0.2, 2, 10], None, [1, 2, 3, 4, 5]),
    "uniform": (E, None, [0.5, 1, 2], [1]),
    "clustered": (C, None, [0.5, 1, 2], [1]),
    "tiny clusters": (X, None, [0.5, 1, 1.7, 2.8], [1, 2, 3]),
}


def load(name):
    if name in OPTIMA:
        return bench.load(name)[0]
    kind, n, seed = name[0], *map(int, name[1:].split("."))
    random = np.random.default_rng([ord(kind), n, seed])
    if kind == "E":
        return np.rint(random.random((n, 2)) * 1e6)
    # C: a cluster per 100 cities, wide. X: 12 clusters so tiny that only the route between them matters.
    clusters, width = (n // 100, 1e4) if kind == "C" else (12, None)
    centers = random.random((clusters, 2)) * 1e6
    around = random.normal(size=(n, 2)) * width if width else random.random((n, 2)) * 1e3
    return np.rint(np.abs(centers[random.integers(clusters, size=n)] + around))


def child(way, name, budget, seed):
    xy = np.asarray(load(name), dtype=float)
    import dashing_salesman as ds

    instance = ds.Instance.from_coordinates(xy, metric="rounded")
    begin = time.perf_counter()
    order = instance.solve(budget, seed=seed, threads=4).order
    wall = time.perf_counter() - begin
    assert sorted(order) == list(range(len(xy)))
    legs = xy[order] - xy[np.roll(order, -1)]
    print(json.dumps({"wall": wall, "cost": float(np.floor(np.hypot(*legs.T) + 0.5).sum())}))


def runs():
    for seed in range(1, 6):
        for group, (names, seconds, per_city, seeds) in GROUPS.items():
            for name in names if seed in seeds else []:
                for step in seconds or per_city:
                    if (name, step) == ("pr1002", 10):
                        continue  # always the optimum
                    yield group, name, step, step if seconds else step * int(name[1:].split(".")[0]) / 1000, seed


def run(file):
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    done = {(r["way"], r["name"], r["step"], r["seed"]) for r in read(file)}
    for turn, (group, name, step, budget, seed) in enumerate(runs()):
        for way in WAYS[turn % len(WAYS) :] + WAYS[: turn % len(WAYS)]:
            if (way, name, step, seed) in done:
                continue
            command = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", "0-3", sys.executable, __file__, "child", way, name, str(budget), str(seed)]
            load1 = os.getloadavg()[0]
            answer = subprocess.run(command, env=os.environ | {"DS_WAY": "" if way == "today" else way}, capture_output=True, text=True)
            result = json.loads(answer.stdout) if answer.returncode == 0 else {"error": answer.stderr[-300:]}
            with open(file, "a") as results:
                print(json.dumps(dict(group=group, way=way, name=name, step=step, seed=seed, load=load1) | result), file=results)
    report(file)


def read(file):
    return [json.loads(line) for line in open(file)] if os.path.exists(file) else []


def report(file):
    results = read(file)
    cost = {(r["way"], r["name"], r["step"], r["seed"]): r["cost"] for r in results if "cost" in r}
    best = {}
    for (_, name, _, _), c in cost.items():
        best[name] = min(c, best.get(name, OPTIMA.get(name, c)))
    print("Percent above the optimum (TSPLIB) or the best tour of any run here: mean (worst)\n")
    print("| Instances | Time |", " | ".join(WAYS), "|\n|---|---|" + "---|" * len(WAYS))
    for group, (names, seconds, per_city, seeds) in GROUPS.items():
        for part in [[name] for name in names] if seconds else [names]:
            for step in seconds or per_city:
                cells = []
                for way in WAYS:
                    e = [100 * (cost[k] / best[k[1]] - 1) for name in part for s in seeds if (k := (way, name, step, s)) in cost]
                    cells.append(f"{statistics.mean(e):.3f} ({max(e):.2f})" if e else "-")
                print(f"| {part[0] if seconds else group} | {step:g} {'s' if seconds else 'ms/city'} |", " | ".join(cells), "|")
    walls = [r["wall"] - (r["step"] if r["group"] == "TSPLIB" else r["step"] * int(r["name"][1:].split(".")[0]) / 1000) for r in results if "wall" in r]
    print("\nLongest time over the budget:", max(walls), "| highest load before a run:", max(r["load"] for r in results), "| failed:", [r for r in results if "error" in r])


if __name__ == "__main__":
    mode, *rest = sys.argv[1:]
    if mode == "child":
        child(rest[0], rest[1], float(rest[2]), int(rest[3]))
    else:
        {"run": run, "report": report}[mode](*rest)
