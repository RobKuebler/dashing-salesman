"""Ticket 17: solve against fast-tsp, linkern and LKH on the public instances, all on four cores.

usage: PYTHON rivals.py RESULTS.jsonl SEEDS SOLVER,... SECONDS INSTANCE ... [SECONDS INSTANCE ...]   (goes on after a stop)

SOLVER is solve, today (both programs in work/), fast-tsp, linkern, lkh (its defaults) or lkh-large (without prices, for
large instances). linkern and LKH only use one core, so four copies with different seeds run at once and the best tour counts.
solve1 and so on use one core. Prints the medians in percent above the best known tour.
"""
import fcntl
import json
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

import crossing
from crossing import bench

HERE = Path(__file__).resolve().parent
PROGRAMS = {"solve": HERE / "work/final", "today": HERE / "work/proto"}
BEST = bench.REF | crossing.OPTIMA


def command(solver, file, seconds, seed, folder, threads):
    out = folder / f"tour{seed}"
    if solver in PROGRAMS:
        return out, [PROGRAMS[solver], file, "tour", seconds, seed, out, threads]
    if solver == "fast-tsp":
        return out, [sys.executable, HERE / "fast_tsp_cores.py", file, seconds, seed, out, threads]
    if solver == "linkern":
        return out, [crossing.WORK / "concorde/concorde/LINKERN/linkern", "-Q", "-s", seed, "-t", seconds, "-R", 2_000_000_000, "-o", out, file]
    lines = [f"PROBLEM_FILE = {file}", f"TOUR_FILE = {out}", "RUNS = 1", f"SEED = {seed}", "MAX_TRIALS = 1000000000", f"TOTAL_TIME_LIMIT = {seconds}", "TRACE_LEVEL = 0"]
    if solver == "lkh-large":
        lines += ["CANDIDATE_SET_TYPE = DELAUNAY PURE", "EXTRA_CANDIDATES = 4", "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA", "SUBGRADIENT = NO"]
    par = folder / f"par{seed}"
    par.write_text("\n".join(lines) + "\n")
    return out, [crossing.WORK / "lkh/LKH-2.0.11/LKH", par]


def order(solver, out):
    text = out.read_text()
    if solver == "linkern":
        return [int(line.split()[0]) for line in text.splitlines()[1:]]
    if solver.startswith("lkh"):
        words = text.split("TOUR_SECTION")[1].split()
        return [int(city) - 1 for city in words[: words.index("-1")]]
    return [int(city) for city in text.split()]


def measure(solver, name, seconds, seed):
    """The cost of the best tour, or None if there is none by twice the time"""
    threads = 1 if solver.endswith("1") else 4
    solver = solver.rstrip("1")
    file = crossing.WORK / "inst" / f"{name}.tsp"
    bench.INST = file.parent
    copies = threads if solver == "linkern" or solver.startswith("lkh") else 1
    with tempfile.TemporaryDirectory(dir=HERE / "work") as folder:
        runs = [command(solver, file, seconds, 10 * seed + copy, Path(folder), threads) for copy in range(copies)]
        limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0"]
        running = []
        for core, (_, run) in enumerate(runs):
            pin = ["taskset", "-c", "0-3" if threads == 4 and copies == 1 else str(core)]
            running.append(subprocess.Popen([*limit, *pin, *map(str, run)], cwd=folder, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        for process in running:
            try:
                process.wait(2 * seconds + (60 if solver == "fast-tsp" else 5))
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        data = bench.load(name)
        costs = [bench.score(*data, order(solver, out)) for out, _ in runs if out.exists()]
        return min(costs, default=None)


def main():
    file, seeds, solvers, *plan = sys.argv[1:]
    seeds, solvers = range(1, int(seeds) + 1), solvers.split(",")
    held = [open(lock, "a") for lock in crossing.LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)
    key = lambda r: (r["solver"], r["name"], r["seconds"], r["seed"])
    cost = {key(r): r["cost"] for r in map(json.loads, open(file))} if Path(file).exists() else {}
    cells, seconds = [], None
    for word in plan:
        if word.replace(".", "").isdigit():
            seconds = float(word)
        else:
            cells.append((word, seconds))
    for seed in seeds:
        for name, seconds in cells:
            for solver in solvers:
                if (solver, name, seconds, seed) not in cost:
                    seconds = int(seconds) if seconds == int(seconds) else seconds
                    cost[solver, name, seconds, seed] = found = measure(solver, name, seconds, seed)
                    with open(file, "a") as results:
                        print(json.dumps(dict(solver=solver, name=name, seconds=seconds, seed=seed, cost=found)), file=results)
    print("| Instance | Time |", " | ".join(solvers), "|\n|---|---|" + "---|" * len(solvers))
    for name, seconds in cells:
        row = []
        for solver in solvers:
            costs = [cost[solver, name, seconds, seed] for seed in seeds]
            row.append("no tour" if None in costs else f"{statistics.median(100 * (c / BEST[name] - 1) for c in costs):.3f}")
        print(f"| {name} | {seconds:g} s |", " | ".join(row), "|")


if __name__ == "__main__":
    main()
