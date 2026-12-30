"""PROTOTYPE for ticket 17: kicks on four threads whose tours get crossed, against today's solve and fast-tsp. About 45 minutes.

usage: PYTHON crossing.py run RESULTS.jsonl | smoke RESULTS.jsonl | report RESULTS.jsonl   (goes on after a stop)

PYTHON needs fast-tsp and numpy. lib-run has to be built from the branch cross-kicked-tours, where DS_WAY picks the way.
Building the matrix for fast-tsp does not count. "today" is what main does with the same time and threads.
"""
import fcntl
import json
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
WORK = Path("/home/robert/Projects/dashing-salesman/.scratch/tsp-solver/bench/work")  # the instances are not in git
sys.path.insert(0, str(HERE.parent / "tsp-solver/bench"))
import bench

LIB_RUN = HERE / "lib-run/target/release/lib-run"
LOCKS = [Path("/tmp/dashing-salesman-bench.lock"), WORK / "bench.lock", Path.home() / ".cache/dashing-salesman-build.lock"]
WAYS = ["today", "cross3", "cross10", "fast-tsp"]
TSPLIB = {"pr1002": [0.2], "pcb3038": [0.2, 1, 2], "fnl4461": [0.2, 2, 10], "xmc10150": [1, 10], "d18512": [2, 10]}
OPTIMA = {"pr1002": 259045, "pcb3038": 137694, "fnl4461": 182566, "xmc10150": 28387, "d18512": 645238}
GENERATED = {  # percent against today; milliseconds per city
    "uniform": ["E3000.11", "E3000.12", "E10000.11", "E10000.12"],
    "clustered": ["C3000.11", "C3000.12", "C10000.11", "C10000.12"],
    "tiny clusters": ["X600.1", "X600.2", "X2000.1", "X2000.2"],
}
PER_CITY = [0.2, 0.5, 1, 2]


def file_of(name, folder):
    if name in TSPLIB:
        return WORK / "inst" / f"{name}.tsp"
    if name[0] != "X":
        return WORK / "tune" / f"{name}.tsp"
    file = folder / f"{name}.tsp"  # 12 clusters so tiny that only the route between them matters
    if not file.exists():
        n, seed = map(int, name[1:].split("."))
        random = np.random.default_rng([88, n, seed])
        xy = np.rint(random.random((12, 2))[random.integers(12, size=n)] * 1e6 + random.random((n, 2)) * 1e3)
        lines = [f"{i} {x:.0f} {y:.0f}" for i, (x, y) in enumerate(xy, 1)]
        file.write_text("\n".join([f"NAME: {name}", "TYPE: TSP", f"DIMENSION: {n}", "EDGE_WEIGHT_TYPE: EUC_2D", "NODE_COORD_SECTION", *lines, "EOF\n"]))
    return file


def runs():
    """(group, instance, step, seconds, seed), one seed after the other, so that a stop leaves complete seeds"""
    for seed in range(1, 6):
        for name, budgets in TSPLIB.items():
            for budget in budgets:
                yield "TSPLIB", name, budget, budget, seed
        for group, names in GENERATED.items() if seed <= 2 else []:
            for name in names:
                for step in PER_CITY if seed == 1 or "30000" not in name else []:
                    yield group, name, step, step * int(name[1:].split(".")[0]) / 1000, seed


def measure(way, file, budget, seed, folder):
    out = folder / "crossing.tour"
    out.unlink(missing_ok=True)
    if way == "fast-tsp":
        command = [sys.executable, HERE / "fast_tsp_cores.py", file, str(budget), str(seed), out, "4"]
    else:
        command = [LIB_RUN, file, "tour", str(budget), str(seed), out, "4"]
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", "0-3"]
    load = os.getloadavg()[0]
    done = subprocess.run([*limit, *command], env=os.environ | {"DS_WAY": "" if way == "today" else way}, capture_output=True, text=True)
    if done.returncode or not out.exists():
        return {"error": f"exit {done.returncode}: {done.stderr[-300:]}"}
    bench.INST = file.parent
    order = [int(city) for city in out.read_text().split()]
    cost = bench.score(*bench.load(file.stem), order)
    assert len(order) == len(set(order)) and cost >= OPTIMA.get(file.stem, 0), (way, file, cost)
    return {"cost": cost, "wall": float(re.search(r"wall=([\d.]+)", done.stderr)[1]), "load": load}


def run(file, smoke):
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)  # nothing else may measure or build meanwhile
    done = {(r["way"], r["name"], r["step"], r["seed"]) for r in read(file) if "cost" in r}
    todo = [r for r in runs() if r[3] <= 0.2] if smoke else list(runs())
    for turn, (group, name, step, budget, seed) in enumerate(todo[: 3 if smoke else None]):
        ways = [way for way in WAYS if way != "fast-tsp" or group == "TSPLIB"]
        for way in ways[turn % len(ways) :] + ways[: turn % len(ways)]:  # another one begins each time
            if (way, name, step, seed) in done:
                continue
            result = measure(way, file_of(name, Path(file).resolve().parent), budget, seed, Path(file).resolve().parent)
            with open(file, "a") as results:
                print(json.dumps(dict(group=group, way=way, name=name, step=step, budget=budget, seed=seed) | result), file=results)
    report(file)


def read(file):
    return [json.loads(line) for line in open(file)] if Path(file).exists() else []


def report(file):
    results = read(file)
    cost = {(r["way"], r["name"], r["step"], r["seed"]): r["cost"] for r in results if "cost" in r}
    print("Median percent above the best known tour (worst)\n\n| Instance | Seconds |", " | ".join(WAYS), "|\n|---|---|" + "---|" * len(WAYS))
    for name, budgets in TSPLIB.items():
        for budget in budgets:
            cells = []
            for way in WAYS:
                e = [100 * (c / OPTIMA[name] - 1) for (w, n, s, _), c in cost.items() if (w, n, s) == (way, name, budget)]
                cells.append(f"{statistics.median(e):.3f} ({max(e):.3f})" if e else "-")
            print(f"| {name} | {budget:g} |", " | ".join(cells), "|")
    ours = [way for way in WAYS[1:] if way != "fast-tsp"]
    print("\nPercent against today, below 0 is shorter: median (worst) of all runs\n\n| Instances | ms per city |", " | ".join(ours), "|\n|---|---|" + "---|" * len(ours))
    for group, names in GENERATED.items():
        for step in PER_CITY:
            cells = []
            for way in ours:
                d = [100 * (c / cost["today", n, s, seed] - 1) for (w, n, s, seed), c in cost.items() if w == way and n in names and s == step and ("today", n, s, seed) in cost]
                cells.append(f"{statistics.median(d):+.3f} ({max(d):+.3f})" if d else "-")
            print(f"| {group} | {step:g} |", " | ".join(cells), "|")
    good = [r for r in results if "cost" in r]
    print("\nLongest time over the budget:", {way: round(max((r["wall"] - r["budget"] for r in good if r["way"] == way), default=0), 3) for way in WAYS})
    print("Highest load before a run:", max((r["load"] for r in good), default=None), "| failed:", [r for r in results if "error" in r])


if __name__ == "__main__":
    mode, file = sys.argv[1:]
    report(file) if mode == "report" else run(file, mode == "smoke")
