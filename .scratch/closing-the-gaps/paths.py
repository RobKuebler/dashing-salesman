"""Ticket 22: paths, solve against fast-tsp, linkern, LKH and OR-Tools on the same cities and times. About 2 hours.

usage: PYTHON paths.py run RESULTS.jsonl [smoke]   (goes on after a stop: finished runs are skipped, failed ones repeated)
       PYTHON paths.py report RESULTS.jsonl

Start it under systemd-run -p MemoryMax=3G -p OOMPolicy=continue: each solver run gets its own 3 GB, this program too.

PYTHON is bench/work/venv (fast-tsp, ortools, numpy), and lib-run is built from the current main.
`fixed` leads from the first to the last city, `free` may begin and end anywhere.

solve takes paths itself, and OR-Tools takes fixed ends. For free ends it and the others get a dummy city, which costs
nothing from all cities. For fixed ends, the others get one more city that is free from the two ends and costs more than
any way between two cities from all others. LKH can also lock an edge, so it gets the coordinates and a locked edge
between the two ends instead.
linkern and LKH use one core, so four copies run at once and the best path counts.
"""
import fcntl
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tsp-solver/bench"))
import fast_tsp_cores
import gate
import numpy as np
from crossing import LIB_RUN, LOCKS, WORK, bench
from rivals import order as order_in

LINKERN = WORK / "concorde/concorde/LINKERN/linkern"
LKH = WORK / "lkh/LKH-2.0.11/LKH"  # ticket 19 picks the strongest setup: change this and lkh_settings
MODES = ["fixed", "free"]
SOLVERS = ["solve", "fast-tsp", "linkern", "lkh", "lkh-large", "ortools"]
BUDGETS, SEEDS = {200: [0.2, 1], 1000: [1, 10], 5000: [1, 10, 60]}, [1, 2, 3]  # seconds by number of cities
ORTOOLS_MOST = 1000  # above, it has no tour in time


def add_city(matrix, mode):
    """The matrix with one more city, the last one, so that its round trips are the paths."""
    n = len(matrix)
    out = np.zeros((n + 1, n + 1), dtype=matrix.dtype)
    out[:n, :n] = matrix
    if mode == "fixed":
        # More than any way between two cities, so moving an end next to the added city always pays.
        out[n, 1 : n - 1] = out[1 : n - 1, n] = 2 * int(matrix.max()) + 2
    return out


def decode(tour, n, mode):
    """The path in a round trip through the added city n, or through the locked edge between the ends."""
    tour = list(tour)
    if n in tour:
        cut = tour.index(n)
        path = tour[cut + 1 :] + tour[:cut]
    else:
        cut = tour.index(0)
        path = tour[cut:] + tour[:cut]
        if path[1] == n - 1:  # read the other way, so that the locked edge closes the cycle
            path = path[:1] + path[:0:-1]
    if mode == "fixed" and path[0] != 0:
        path.reverse()
    return path


def cost_of(data, tour, mode):
    """Raises ValueError if the path in this round trip misses a city or has the wrong ends."""
    return gate.cost_of(data, "EUC_2D", decode(tour, len(data), mode), mode)


def write_matrix(file, matrix):
    rows = "\n".join(" ".join(map(str, row[: i + 1])) for i, row in enumerate(matrix.tolist()))
    file.write_text(f"NAME: x\nTYPE: TSP\nDIMENSION: {len(matrix)}\nEDGE_WEIGHT_TYPE: EXPLICIT\n"
                    f"EDGE_WEIGHT_FORMAT: LOWER_DIAG_ROW\nEDGE_WEIGHT_SECTION\n{rows}\nEOF\n")


def lkh_settings(solver, matrix):
    """lkh: the defaults. lkh-large: without prices, for many cities (Delaunay candidates need coordinates)."""
    if solver != "lkh-large":
        return []
    if matrix:
        return ["SUBGRADIENT = NO", "INITIAL_TOUR_ALGORITHM = GREEDY"]
    return ["CANDIDATE_SET_TYPE = DELAUNAY PURE", "EXTRA_CANDIDATES = 4", "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA", "SUBGRADIENT = NO"]


def lkh_parameters(folder, name, problem, seconds, seed, extra):
    out, par = folder / f"{name}.tour", folder / f"{name}.par"
    lines = [f"PROBLEM_FILE = {problem}", f"TOUR_FILE = {out}", "RUNS = 1", f"SEED = {seed}", "MAX_TRIALS = 1000000000",
             f"TOTAL_TIME_LIMIT = {seconds}", "TRACE_LEVEL = 0", *extra]
    par.write_text("\n".join(lines) + "\n")
    return out, [LKH, par]


def limited(cores, command):
    return ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", cores, *map(str, command)]


def at_once(commands, folder, timeout):
    """Runs (cores, command) pairs side by side and kills what is not done in time. Returns what went wrong with those
    that ended by themselves."""
    running = []
    for i, one in enumerate(commands):
        with open(folder / f"{i}.log", "w") as log:
            running.append(subprocess.Popen(limited(*one), cwd=folder, stdin=subprocess.DEVNULL, stdout=log, stderr=log))
    deadline = time.monotonic() + timeout
    failures = []
    for i, process in enumerate(running):
        try:
            if process.wait(max(0, deadline - time.monotonic())):
                failures.append(f"exit {process.returncode}: {(folder / f'{i}.log').read_text(errors='replace')[-300:]}")
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    return failures


def measure(solver, file, mode, seconds, seed):
    """{"cost": of the best path, "wall": seconds until all had ended}. The cost is None if there is no path by twice
    the time (plus what reading and building take), and then "error" says so if a program failed instead."""
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    n = len(data)
    (WORK / "paths22").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK / "paths22") as folder:  # not /tmp, which is memory
        folder = Path(folder)
        if solver in ("solve", "fast-tsp", "ortools"):
            out = folder / "tour"
            if solver == "solve":
                commands = [("0-3", [LIB_RUN, file, mode, seconds, seed, out, 4])]
            else:
                commands = [("0-3" if solver == "fast-tsp" else str(bench.CORE), [sys.executable, __file__, "child", solver, file, mode, seconds, seed, out])]
            outs, timeout = [out], 2 * seconds + 60  # untimed imports and matrix
        else:
            timeout = 2 * seconds + 5
            native = solver.startswith("lkh") and mode == "fixed"
            if native:
                problem = folder / "fixed.tsp"
                problem.write_text(file.read_text().split("EOF")[0].rstrip() + f"\nFIXED_EDGES_SECTION\n1 {n}\n-1\nEOF\n")
            else:
                problem = folder / "dummy.tsp"
                write_matrix(problem, add_city(bench.full_matrix(data, metric, np.int64), mode))
            allowance = 0
            if solver.startswith("lkh") and not native:
                # LKH counts reading the matrix, which only the conversion brought. That time comes on top, and with it
                # the start of the process and finding candidate edges, both in LKH's favour.
                _, command = lkh_parameters(folder, "read", problem, 0, seed, ["SUBGRADIENT = NO"])
                began = time.monotonic()
                at_once([("0", command)], folder, 60)
                allowance = time.monotonic() - began
            outs, commands = [], []
            for copy in range(4):
                if solver == "linkern":
                    out = folder / f"{copy}.tour"
                    command = [LINKERN, "-Q", "-s", 10 * seed + copy, "-t", seconds, "-R", 2_000_000_000, "-o", out, problem]
                    timeout = 2 * seconds + 60  # it does not count reading the matrix either
                else:
                    out, command = lkh_parameters(folder, str(copy), problem, round(seconds + allowance, 2), 10 * seed + copy, lkh_settings(solver, not native))
                    timeout = 2 * seconds + 2 * allowance + 5
                outs.append(out)
                commands.append((str(copy), command))
        began = time.monotonic()
        failures = at_once(commands, folder, timeout)
        wall = round(time.monotonic() - began, 2)
        costs = []
        for out in outs:
            try:
                order = order_in(solver, out)
                if solver in ("solve", "ortools") and n not in order:  # they wrote the path itself
                    costs.append(gate.cost_of(data, metric, order, mode))
                else:
                    costs.append(cost_of(data, order, mode))
            except (OSError, ValueError, IndexError):  # no tour, a half written one, or wrong ends
                pass
        error = {"error": failures[0]} if failures and not costs else {}
        return {"cost": min(costs, default=None), "wall": wall, **error}


def child(solver, file, mode, seconds, seed, out):
    """fast-tsp and OR-Tools, in a process of their own. Building the matrix is not timed, in their favour."""
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    n = len(data)
    if solver == "fast-tsp":
        import fast_tsp

        if mode == "fixed":  # It only takes distances up to 65,535, also to the added city, so half of that for the cities.
            fast_tsp_cores.LARGEST = np.iinfo(np.uint16).max // 2 - 2
        matrix = add_city(fast_tsp_cores.matrix(data, metric).astype(np.int64), mode).astype(np.uint16)
        tour = fast_tsp.find_tour(matrix, duration_seconds=seconds, max_threads=4, seed=seed)
    else:
        from ortools.constraint_solver import pywrapcp, routing_enums_pb2 as e

        matrix = bench.full_matrix(data, metric, np.int64)
        if mode == "free":
            matrix = add_city(matrix, mode)
        matrix = matrix.tolist()
        began = time.perf_counter()
        ends = ([0], [n - 1]) if mode == "fixed" else ([n], [n])
        manager = pywrapcp.RoutingIndexManager(len(matrix), 1, *ends)
        routing = pywrapcp.RoutingModel(manager)
        routing.SetArcCostEvaluatorOfAllVehicles(routing.RegisterTransitMatrix(matrix))
        search = pywrapcp.DefaultRoutingSearchParameters()
        search.first_solution_strategy = e.FirstSolutionStrategy.PATH_CHEAPEST_ARC
        search.local_search_metaheuristic = e.LocalSearchMetaheuristic.GUIDED_LOCAL_SEARCH
        search.time_limit.FromMilliseconds(max(1, int(1000 * (seconds - time.perf_counter() + began))))
        found = routing.SolveWithParameters(search)
        tour, i = [], routing.Start(0)
        while found and not routing.IsEnd(i):
            tour.append(manager.IndexToNode(i))
            i = found.Value(routing.NextVar(i))
        if found and mode == "fixed":
            tour.append(n - 1)
    Path(out).write_text(" ".join(map(str, tour)))


def instance(kind, n):
    """Uniform (E) and clustered (C) cities of the DIMACS challenge generators."""
    file = WORK / "paths22" / f"{kind}{n}.861.tsp"
    if not file.exists():
        file.parent.mkdir(exist_ok=True)
        generator = WORK / "codes" / {"E": "portgen", "C": "portcgen"}[kind]
        text = subprocess.run([generator, str(n), "861"], capture_output=True, text=True, check=True).stdout
        file.write_text(text)
    return file


def read(file):
    return [json.loads(line) for line in open(file)] if Path(file).exists() else []


key = lambda one: (one["solver"], one["kind"], one["n"], one["mode"], one["seconds"], one["seed"])


def run(file, smoke):
    missing = [str(program) for program in (LIB_RUN, LINKERN, LKH) if not program.exists()]
    if missing:
        sys.exit(f"missing: {missing}")
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)  # nothing else may measure or build meanwhile
    finished = {key(one) for one in read(file) if "error" not in one}
    turn = 0
    for seed in SEEDS[:1] if smoke else SEEDS:
        for n, budgets in BUDGETS.items():
            for seconds in budgets[:1] if smoke else budgets:
                for kind in "EC":
                    for mode in MODES:
                        turn += 1  # another solver begins each time, so that slow drifts hit all of them
                        for solver in SOLVERS[turn % len(SOLVERS) :] + SOLVERS[: turn % len(SOLVERS)]:
                            one = dict(solver=solver, kind=kind, n=n, mode=mode, seconds=seconds, seed=seed)
                            if solver == "ortools" and (seed > 1 or n > ORTOOLS_MOST):  # it takes no seed
                                continue
                            if key(one) not in finished:
                                one |= measure(solver, instance(kind, n), mode, seconds, seed)
                                with open(file, "a") as results:
                                    print(json.dumps(one), file=results, flush=True)
    report(file)


def report(file):
    runs = list({key(r): r for r in read(file)}.values())  # a repeat replaces a failure
    best = {}
    for r in runs:
        if r["cost"] is not None:
            cell = r["kind"], r["n"], r["mode"]
            best[cell] = min(best.get(cell, r["cost"]), r["cost"])
    print("Median percent above the best path of any run. no path: at least one seed had none in time.")
    for mode in MODES:
        print(f"\n{mode} ends\n| Cities | Time | {' | '.join(SOLVERS)} |\n|---|---|{'---|' * len(SOLVERS)}")
        for kind in "EC":
            for n, budgets in BUDGETS.items():
                for seconds in budgets:
                    cells = []
                    for solver in SOLVERS:
                        costs = [r["cost"] for r in runs if (r["solver"], r["kind"], r["n"], r["mode"], r["seconds"]) == (solver, kind, n, mode, seconds)]
                        if not costs:
                            cells.append("-")
                        elif None in costs:
                            cells.append("no path")
                        else:
                            cells.append(f"{100 * (statistics.median(costs) / best[kind, n, mode] - 1):.2f}")
                    print(f"| {kind}{n} | {seconds:g} s | {' | '.join(cells)} |")
    print("\nLongest wall time over the budget, all copies:", {s: max(round(r["wall"] - r["seconds"], 2) for r in runs if r["solver"] == s) for s in {r["solver"] for r in runs}})
    print("Failed runs:", [r for r in runs if "error" in r])


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "child":
        solver, file, mode, seconds, seed, out = rest
        child(solver, Path(file), mode, float(seconds), int(seed), out)
    elif what == "run":
        run(rest[0], rest[1:] == ["smoke"])
    else:
        report(rest[0])
