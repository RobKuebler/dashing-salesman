"""Ticket 13: solve, fast-tsp and OR-Tools on the instances and time limits of fast-tsp's comparison page. About 30 minutes.

usage: PYTHON libraries.py run RESULTS.jsonl [smoke]   (goes on after a stop: finished runs are skipped)
       PYTHON libraries.py report RESULTS.jsonl

PYTHON needs dashing-salesman (built from main), fast-tsp, ortools and numpy. Only the call of the solver is
timed. Building the matrix for fast-tsp and OR-Tools is not, which is in their favour: solve gets coordinates.
"""

import fcntl
import json
import os
import statistics
import subprocess
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "tsp-solver/bench"))
import bench
import numpy as np

OPTIMA = {"berlin52": 7542, "kroA200": 29368, "pcb442": 50778, "pr1002": 259045, "pcb3038": 137694, "fnl4461": 182566}
BUDGETS, SEEDS = [0.2, 2, 10], [1, 2, 3, 4, 5]
SOLVERS = {"solve": 1, "solve-4": 4, "fast-tsp": 1, "fast-tsp-4": 4, "ortools": 1}  # with their threads
LOCKS = ["/tmp/dashing-salesman-bench.lock", str(bench.WORK / "bench.lock"), os.path.expanduser("~/.cache/dashing-salesman-build.lock")]


def child(solver, name, budget, seed, out):
    if solver in ("fast-tsp", "ortools"):
        return bench.child(solver, name, budget, seed, out)
    data, metric = bench.load(name)
    if solver.startswith("solve"):
        import dashing_salesman as ds

        assert metric == "EUC_2D"
        begin = time.perf_counter()
        tour = ds.Instance.from_coordinates(data, metric="rounded").solve(time_budget=budget, seed=seed, threads=SOLVERS[solver]).order
    else:
        import fast_tsp

        matrix = bench.full_matrix(data, metric, np.uint16)
        begin = time.perf_counter()
        tour = fast_tsp.find_tour(matrix, duration_seconds=budget, max_threads=SOLVERS[solver], seed=seed)
    wall = time.perf_counter() - begin
    Path(out).write_text(json.dumps({"wall": wall, "tour": [int(city) for city in tour]}))


def measure(solver, name, budget, seed, folder):
    out = folder / "tour13.json"
    out.unlink(missing_ok=True)
    cores = f"0-{SOLVERS[solver] - 1}" if SOLVERS[solver] > 1 else "2"
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", cores]
    result = dict(solver=solver, instance=name, budget=budget, seed=seed, load=os.getloadavg()[0])
    try:
        done = subprocess.run([*limit, sys.executable, __file__, "child", solver, name, str(budget), str(seed), out], capture_output=True, text=True, timeout=budget * 2 + 60)
        if not out.exists():
            return result | {"error": f"exit {done.returncode}: {done.stderr[-300:]}"}
        answer = json.loads(out.read_text())
        cost = bench.score(*bench.load(name), answer["tour"])
        assert cost >= OPTIMA[name], f"{name}: {cost} is below the optimum"
        return result | {"wall": answer["wall"], "cost": cost, "excess": 100 * (cost / OPTIMA[name] - 1)}
    except (subprocess.TimeoutExpired, ValueError) as error:
        return result | {"error": repr(error)[:300]}


def read(file):
    return [json.loads(line) for line in open(file)] if Path(file).exists() else []


def run(file, smoke):
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)  # nothing else may measure or build meanwhile
    key = lambda one: (one["solver"], one["instance"], one["budget"], one["seed"])
    finished = {key(one) for one in read(file) if "error" not in one}
    solvers = list(SOLVERS)
    turn = 0
    for seed in SEEDS[:1] if smoke else SEEDS:
        for budget in BUDGETS[:1] if smoke else BUDGETS:
            for name in OPTIMA:
                turn += 1  # another solver begins each time, so that slow drifts hit all of them
                for solver in solvers[turn % len(solvers) :] + solvers[: turn % len(solvers)]:
                    if solver == "ortools" and seed > 1:
                        continue  # it takes no seed
                    if (solver, name, budget, seed) not in finished:
                        with open(file, "a") as results:
                            print(json.dumps(measure(solver, name, budget, seed, Path(file).parent)), file=results)
    report(file)


def report(file):
    runs = {(r["solver"], r["instance"], r["budget"], r["seed"]): r for r in read(file)}  # a repeat replaces a failure
    print("Median percent above the optimum (worst run), and how many runs found the optimum")
    for budget in BUDGETS:
        print(f"\n{budget:g} s\n| Instance | {' | '.join(SOLVERS)} |\n|---|{'---|' * len(SOLVERS)}")
        for name in OPTIMA:
            cells = []
            for solver in SOLVERS:
                cell = [r for r in runs.values() if (r["solver"], r["instance"], r["budget"]) == (solver, name, budget)]
                good = [r["excess"] for r in cell if "error" not in r]
                failed = f", {len(cell) - len(good)} failed" if len(good) < len(cell) else ""
                cells.append((f"{statistics.median(good):.2f} ({max(good):.2f}) {good.count(0.0)}/{len(good)}" if good else "-") + failed)
            print(f"| {name} | {' | '.join(cells)} |")
    walls = [(r["wall"] - r["budget"], r["solver"], r["instance"], r["budget"]) for r in runs.values() if "wall" in r]
    print("\nLongest time over the budget:", *[f"{s}: {max(w for w in walls if w[1] == s)}" for s in SOLVERS if any(w[1] == s for w in walls)], sep="\n")
    print("Highest load before a run:", max(r["load"] for r in runs.values()), "\nFailed runs:", [r for r in runs.values() if "error" in r])


if __name__ == "__main__":
    mode, *rest = sys.argv[1:]
    if mode == "child":
        child(rest[0], rest[1], float(rest[2]), int(rest[3]), rest[4])
    elif mode == "run":
        run(rest[0], rest[1:] == ["smoke"])
    else:
        report(rest[0])
