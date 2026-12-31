"""Ticket 21: solve on four cores against cuOpt on the GPU, on the public instances. About 3 hours.

usage: PYTHON cuopt_compare.py run RESULTS.jsonl [smoke]   (goes on after a stop)
       PYTHON cuopt_compare.py report RESULTS.jsonl

PYTHON needs numpy and cuOpt (~/.cache/dashing-salesman-cuopt-venv). lib-run has to be built from main.
The clock of both starts when the input is in memory: coordinates for solve, the finished distance matrix for
cuOpt. Building the matrix, imports and the GPU's start (a tiny solve first) do not count, cuOpt's copy to the
GPU does. cuOpt may use every core, solve four. As elsewhere, a tour later than twice the time does not count.
cuOpt takes no seed, so its seeds are only repeats.
"""
import fcntl
import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import numpy as np

import crossing
import libraries
from crossing import bench

bench.INST = crossing.WORK / "inst"
BEST = libraries.OPTIMA | crossing.OPTIMA | bench.REF | {"pla33810": 66048945}
NAMES = ["berlin52", "kroA200", "pcb442", "pr1002", "pcb3038", "fnl4461", "E10k.0", "C10k.0", "xmc10150",
         "d18512", "E31k.0", "C31k.0", "pla33810", "pla85900", "E100k.0", "C100k.0"]  # by size
BUDGETS, SEEDS = [1, 10, 60, 300], [1, 2, 3]  # 300 s only once
MEMORY = "10G"  # of 15: the matrix is in RAM before it goes to the GPU
TOO_LARGE = ("GPU memory", "host RAM")  # no other time or seed can help


def matrix(data, metric):
    out = np.empty((len(data), len(data)), dtype=np.float32)
    for row, city in zip(out, data):
        row[:] = bench.rounded(np.hypot(*(data - city).T), metric)
    return out


def tour(route):
    """cuOpt's one route starts and ends at city 0."""
    assert route[0] == route[-1] == 0, route[:3]
    return route[:-1]


def reason(code, text):
    if re.search(r"out[_ ]of[_ ]memory", text, re.IGNORECASE):
        return "GPU memory"
    if code in (137, -9) or "MemoryError" in text or "Unable to allocate" in text:
        return "host RAM"
    return "other: " + (text.strip().splitlines() or [f"exit {code}"])[-1][:200]


def child(name, budget, out):
    from cuopt import routing

    def solve(data, metric, seconds):
        model = routing.DataModel(len(data), 1)
        model.add_cost_matrix(matrix(data, metric))  # it keeps a copy: ours is freed at once
        settings = routing.SolverSettings()
        settings.set_time_limit(seconds)
        began = time.perf_counter()
        answer = routing.Solve(model, settings)
        wall = time.perf_counter() - began
        if answer.get_status() not in (0, routing.SolutionStatus.SUCCESS):
            sys.exit(f"{answer.get_message()} {answer.get_error_message()}")
        return answer.get_route()["location"].to_arrow().to_pylist(), wall

    solve(np.random.default_rng(1).random((20, 2)) * 1000, "EUC_2D", 1)
    route, wall = solve(*bench.load(name), budget)
    Path(out).write_text(json.dumps({"wall": wall, "tour": tour(route)}))


def measure(solver, name, budget, seed, folder):
    out = folder / "tour"
    out.unlink(missing_ok=True)
    data, metric = bench.load(name)
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={MEMORY}", "-p", "MemorySwapMax=0"]
    if solver == "cuopt":
        command = [sys.executable, __file__, "child", name, str(budget), out]
    else:
        command = ["taskset", "-c", "0-3", crossing.LIB_RUN, bench.INST / f"{name}.tsp", "tour", str(budget), str(seed), out, "4"]
    result = dict(solver=solver, name=name, budget=budget, seed=seed, cities=len(data), load=os.getloadavg()[0])
    if solver == "cuopt":
        result["gpu"] = gpu("name,memory.total")
    try:
        # The slack is for what does not count: imports, the matrix and the GPU's start.
        done = subprocess.run([*limit, "choom", "-n", "1000", "--", *command], capture_output=True, text=True, timeout=2 * budget + 180)
    except subprocess.TimeoutExpired:
        return result | {"failed": "time"}
    if done.returncode or not out.exists():
        return result | {"failed": reason(done.returncode, done.stderr + done.stdout)}
    if solver == "cuopt":
        answer = json.loads(out.read_text())
        order, wall = answer["tour"], answer["wall"]
    else:
        order, wall = [int(city) for city in out.read_text().split()], float(re.search(r"wall=([\d.]+)", done.stderr)[1])
    try:
        cost = bench.score(data, metric, order)
    except ValueError as error:
        return result | {"failed": f"other: {error}"}
    return result | {"cost": cost, "wall": wall}


def gpu(query):
    return subprocess.run(["nvidia-smi", f"--query-gpu={query}", "--format=csv,noheader,nounits"], capture_output=True, text=True, check=True).stdout.strip()


def run(file, smoke):
    if not crossing.LIB_RUN.exists():
        sys.exit(f"Build lib-run first: {crossing.LIB_RUN} is missing.")
    held = []
    for lock in crossing.LOCKS:  # in this order, waiting for whoever holds them
        held.append(open(lock, "a"))
        fcntl.flock(held[-1], fcntl.LOCK_EX)
    used = int(gpu("memory.used"))
    if used > 200:
        sys.exit(f"Others hold {used} MiB of GPU memory (voxtype?), which cuOpt would miss. Stop them first.")
    finished = libraries.read(file)
    done = {(r["solver"], r["name"], r["budget"], r["seed"]) for r in finished}  # also those without a tour
    reused = {(r["solver"], r["name"], r["budget"]) for r in finished if "from" in r}  # its one seed stands for all
    too_large = {r["name"] for r in finished if r["solver"] == "cuopt" and r.get("failed") in TOO_LARGE}
    hung = {(r["name"], r["budget"]) for r in finished if r["solver"] == "cuopt" and r.get("failed") == "time"}
    for name in NAMES[:1] if smoke else NAMES:
        for budget in BUDGETS[:1] if smoke else BUDGETS:
            for seed in SEEDS[:1] if smoke or budget == 300 else SEEDS:
                for solver in ("cuopt", "solve"):
                    # A hang costs minutes each time, so one repeat is enough to know.
                    if (solver, name, budget, seed) in done or (solver, name, budget) in reused:
                        continue
                    if solver == "cuopt" and (name in too_large or (name, budget) in hung):
                        continue
                    with tempfile.TemporaryDirectory() as folder:
                        result = measure(solver, name, budget, seed, Path(folder))
                    with open(file, "a") as results:
                        print(json.dumps(result), file=results, flush=True)
                    if solver == "cuopt" and result.get("failed") in TOO_LARGE:
                        too_large.add(name)
                    if solver == "cuopt" and result.get("failed") == "time":
                        hung.add((name, budget))
    report(file)


def report(file):
    runs = libraries.read(file)
    print("GPU (name, MiB):", *sorted({r["gpu"] for r in runs if "gpu" in r}))
    print("\nMedian percent above the best known tour (worst). No tour: none by twice the time.\n")
    print("| Instance | Cities | Seconds | solve | cuOpt |\n|---|---|---|---|---|")
    cells = {}
    for r in runs:
        cells.setdefault((r["cities"], r["name"], r["budget"]), {}).setdefault(r["solver"], {})[r["seed"]] = r  # a repeat replaces a failure
    for (cities, name, budget), solvers in sorted(cells.items()):
        row = []
        for solver in ("solve", "cuopt"):
            repeats = solvers.get(solver, {}).values()
            good = [100 * (r["cost"] / BEST[name] - 1) for r in repeats if "cost" in r and r["wall"] <= 2 * budget]
            late = f", {len(repeats) - len(good)} without tour" if good and len(good) < len(repeats) else ""
            why = "".join(sorted({f" ({r['failed']})" for r in repeats if r.get("failed") in TOO_LARGE}))
            mark = "*" if any("from" in r for r in repeats) else ""
            row.append(f"{statistics.median(good):.2f} ({max(good):.2f}){mark}{late}" if good else f"no tour{why}" if repeats else "-")
        print(f"| {name} | {cities:,} | {budget:g} |", " | ".join(row), "|")
    if any("from" in r for r in runs):
        print("\n* reused from ticket 20, one seed")
    # A size fails if a memory ran out, or if cuOpt never had a tour in time.
    cuopt = [r for r in runs if r["solver"] == "cuopt"]
    in_time = {r["name"] for r in cuopt if "cost" in r and r["wall"] <= 2 * r["budget"]}
    failed = {r["name"]: (r["cities"], "time") for r in cuopt if r["name"] not in in_time and not r.get("failed", "").startswith("other")}
    failed |= {r["name"]: (r["cities"], r["failed"]) for r in cuopt if r.get("failed") in TOO_LARGE}
    print("\nSizes that failed:")
    for name, (cities, why) in sorted(failed.items(), key=lambda item: item[1]):
        print(f"- {name} ({cities:,} cities): {why}")
    print("\nLongest time over the budget:", {s: round(max((r["wall"] - r["budget"] for r in runs if r["solver"] == s and "wall" in r), default=0), 2) for s in ("solve", "cuopt")})
    print("Highest load before a run:", max((r["load"] for r in runs), default=None), "| other failures:", [r for r in runs if r.get("failed", "").startswith("other")])


if __name__ == "__main__":
    mode, *rest = sys.argv[1:]
    if mode == "child":
        child(rest[0], float(rest[1]), rest[2])
    elif mode == "run":
        run(rest[0], rest[1:] == ["smoke"])
    else:
        report(rest[0])
