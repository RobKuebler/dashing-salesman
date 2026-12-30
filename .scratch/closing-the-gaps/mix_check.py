"""Ticket 15: the mix in the library against main, before the merge. About 35 minutes.

usage: PYTHON mix_check.py run RESULTS.jsonl PYTHON_MAIN PYTHON_NEW | report RESULTS.jsonl   (goes on after a stop)

The two PYTHONs have dashing-salesman from main and from the branch. PYTHON_NEW also needs fast-tsp.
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

KINDS = ["uniform", "clustered", "uniform path", "clustered path", "tiniest clusters"]


def runs():
    for seed in (1, 2):
        for threads in (4, 2) if seed == 1 else (4,):
            for kind in KINDS:
                for cities in (2000, 10000):
                    for step in (0.4, 1, 2.5):
                        yield kind, cities, step, step * cities / 1000, threads, seed
    for seed in range(1, 6):
        for name in ("pr1002", "pcb3038", "fnl4461"):
            for budget in (0.2, 2, 10):
                yield name, 0, budget, budget, 4, seed


def child(which, kind, cities, budget, threads, seed):
    import dashing_salesman as ds

    if kind in OPTIMA:
        xy, ends = np.asarray(bench.load(kind)[0], dtype=float), {}
    else:
        random = np.random.default_rng([KINDS.index(kind) % 2, cities, seed])
        clusters, width = (12, 1.0) if "tiniest" in kind else (cities // 100, 1e4)  # on a map of 1,000,000
        xy = random.random((cities, 2)) * 1e6
        if "uniform" not in kind:
            xy = (random.random((clusters, 2)) * 1e6)[random.integers(clusters, size=cities)] + random.random((cities, 2)) * width
        ends = dict(path=True, start=0) if "path" in kind else {}
    if which == "fast-tsp":
        import fast_tsp

        matrix = bench.full_matrix(bench.load(kind)[0], "EUC_2D", np.uint16)
        begin = time.perf_counter()
        order = fast_tsp.find_tour(matrix, duration_seconds=budget, max_threads=threads, seed=seed)
        cost = bench.score(*bench.load(kind), order)
    else:
        instance = ds.Instance.from_coordinates(xy, metric="rounded" if kind in OPTIMA else "euclidean", **ends)
        begin = time.perf_counter()
        cost = instance.solve(budget, seed=seed, threads=threads).cost
    print(json.dumps({"wall": time.perf_counter() - begin, "cost": float(cost)}))


def run(file, main, new):
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    done = {tuple(r["key"]) for r in read(file)}
    for turn, (kind, cities, step, budget, threads, seed) in enumerate(runs()):
        ways = {"main": main, "new": new} | ({"fast-tsp": new} if kind in OPTIMA else {})
        for which in list(ways)[turn % len(ways) :] + list(ways)[: turn % len(ways)]:
            key = (which, kind, cities, step, threads, seed)
            if key in done:
                continue
            command = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", f"0-{threads - 1}", ways[which], __file__, "child", which, kind, str(cities), str(budget), str(threads), str(seed)]
            load = os.getloadavg()[0]
            answer = subprocess.run(command, capture_output=True, text=True)
            result = json.loads(answer.stdout) if answer.returncode == 0 else {"error": answer.stderr[-300:]}
            with open(file, "a") as results:
                print(json.dumps(dict(key=key, load=load, budget=budget) | result), file=results)
    report(file)


def read(file):
    return [json.loads(line) for line in open(file)] if os.path.exists(file) else []


def report(file):
    results = read(file)
    cost = {tuple(r["key"]): r["cost"] for r in results if "cost" in r}
    print("Percent that the new one is longer than main, one number per instance\n\n| Kind | Cities | Threads | 0.4 ms per city | 1 ms | 2.5 ms |\n|---|---|---|---|---|---|")
    for kind in KINDS:
        for cities in (2000, 10000):
            for threads, seeds in ((4, (1, 2)), (2, (1,))):
                cells = [", ".join(f"{100 * (cost['new', *rest] / cost['main', *rest] - 1):+.3f}" for seed in seeds if ("new", *(rest := (kind, cities, step, threads, seed))) in cost and ("main", *rest) in cost) for step in (0.4, 1, 2.5)]
                print(f"| {kind} | {cities} | {threads} |", " | ".join(cells), "|")
    print("\nPercent above the optimum, four threads: median (worst) of five seeds\n\n| Instance | Time | main | new | fast-tsp |\n|---|---|---|---|---|")
    for name in ("pr1002", "pcb3038", "fnl4461"):
        for budget in (0.2, 2, 10):
            cells = []
            for which in ("main", "new", "fast-tsp"):
                e = [100 * (cost[k] / OPTIMA[name] - 1) for seed in range(1, 6) if (k := (which, name, 0, budget, 4, seed)) in cost]
                cells.append(f"{statistics.median(e):.2f} ({max(e):.2f})" if e else "-")
            print(f"| {name} | {budget:g} s |", " | ".join(cells), "|")
    print("\nLongest time over the budget:", max(r["wall"] - r["budget"] for r in results if "wall" in r), "| highest load before a run:", max(r["load"] for r in results), "| failed:", [r for r in results if "error" in r])


if __name__ == "__main__":
    mode, *rest = sys.argv[1:]
    if mode == "child":
        child(rest[0], rest[1], int(rest[2]), float(rest[3]), int(rest[4]), int(rest[5]))
    else:
        {"run": run, "report": report}[mode](*rest)
