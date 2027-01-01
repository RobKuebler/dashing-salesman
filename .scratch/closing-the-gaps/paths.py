"""Ticket 22: paths, solve against fast-tsp, linkern, LKH and OR-Tools on the same cities and times. About 2 hours.

usage: PYTHON paths.py run RESULTS.jsonl [smoke|CITIES]   (goes on after a stop: finished runs are skipped, failed ones repeated)
       PYTHON paths.py report RESULTS.jsonl

Start it under systemd-run -p MemoryMax=3G -p OOMPolicy=continue: each solver run gets its own 3 GB, this program too.

PYTHON is bench/work/venv (fast-tsp, ortools, numpy), and lib-run is built from the current main.
`fixed` leads from the first to the last city, `free` may begin and end anywhere.

solve takes paths itself, and OR-Tools takes fixed ends. For free ends it and the others get a dummy city, which costs
nothing from all cities. For fixed ends, the others get one more city that is free from the two ends and costs more than
any way between two cities from all others. LKH can also lock an edge, so it gets the coordinates and a locked edge
between the two ends instead.

LKH is ticket 19's setup: 3.0.15, four threads and runs, without prices. Its Delaunay candidates need coordinates, so for
matrices (free ends) `run` first tries the candidates that work there on other generated instances and takes, for every
size and time, the setting that was best. linkern uses one core, so four copies run at once and the best path counts.
A solver without a path in time is a result, "no path" in the table: nobody gets extra time or another try. Only reading
the converted matrix is not charged with 5,000 cities: linkern's cutoff, and LKH's limit and cutoff, are longer by the
longest time the program itself needed on these matrices for a run that hardly searches (linkern without kicks, LKH
without prices and a limit of 1 ms), which also covers its start and first candidates or tour, in its favour. OR-Tools'
clock starts after it has taken in the matrix. As in ticket
19, linkern and LKH are killed at 1.1 times the limit plus 1 s, and so is solve. A path from fast-tsp or OR-Tools does
not count if the call took longer than that.

Ticket 27, 10,000 cities: only the time to parse the matrix comes on top, measured by stopping linkern and LKH as soon as
they have read it (PARSE_TIMES). Each solver run still has 3 GB; one that needs more is listed as "over 3 GB".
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
LKH = WORK / "lkh-threads/LKH-3.0.15-Threads/LKH"
MODES = ["fixed", "free"]
# Ticket 19's setup for coordinates.
LKH_COORDINATES = ["CANDIDATE_SET_TYPE = DELAUNAY PURE", "EXTRA_CANDIDATES = 4", "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA", "SUBGRADIENT = NO"]
# What LKH's source allows for a matrix, ALPHA and POPMUSIC candidates, with and without prices.
LKH_MATRIX = {f"{candidates} prices={prices} {start}": [f"CANDIDATE_SET_TYPE = {candidates}", f"SUBGRADIENT = {prices}", f"INITIAL_TOUR_ALGORITHM = {start}"]
              for candidates in ("ALPHA", "POPMUSIC") for prices in ("NO", "YES") for start in ("WALK", "GREEDY")}
TUNING = HERE / "results/paths22-lkh-settings.jsonl"
READ_TIMES = HERE / "results/paths22-read-times.json"
PARSE_TIMES = HERE / "results/paths27-read-times.json"
LARGE = 5000  # from here on reading the matrix is not charged
SOLVERS = ["solve", "fast-tsp", "linkern", "lkh", "ortools"]
BUDGETS, SEEDS = {200: [0.2, 1], 1000: [1, 10], 5000: [1, 10, 60], 10_000: [1, 10, 60]}, [1, 2, 3]  # seconds by number of cities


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
    rows = "\n".join(" ".join(map(str, row[: i + 1].tolist())) for i, row in enumerate(matrix))  # all at once needs 4 GB at 10,000
    file.write_text(f"NAME : x\nTYPE : TSP\nDIMENSION : {len(matrix)}\nEDGE_WEIGHT_TYPE : EXPLICIT\n"
                    f"EDGE_WEIGHT_FORMAT : LOWER_DIAG_ROW\nEDGE_WEIGHT_SECTION\n{rows}\nEOF\n")


def late(seconds):
    """A path after this does not count (ticket 19)."""
    return 1.1 * seconds + 1


def shared_rows(matrix):
    """matrix.tolist() with one int object per distance, not per entry, which takes 3.6 GB at 10,000 cities."""
    of = list(range(int(matrix.max()) + 1)).__getitem__
    return [list(map(of, row.tolist())) for row in matrix]


def out_of_memory(run):
    return run.get("error", "").startswith(("exit -9:", "exit 137:"))  # our own kill at the deadline is no error


def done(run):
    """Whether this run is a result: a program that broke down is run again."""
    return "error" not in run or out_of_memory(run)


def lkh_parameters(folder, problem, seconds, seed, extra, reading=0):
    out, par = folder / "lkh.tour", folder / "lkh.par"
    # The last tenth of the time is for merging the four tours.
    lines = [f"PROBLEM_FILE = {problem}", f"TOUR_FILE = {out}", "THREADS = 4", "RUNS = 4", f"SEED = {seed}",
             "MAX_TRIALS = 1000000000", f"TOTAL_TIME_LIMIT = {round(0.9 * seconds + reading, 3)}", "TRACE_LEVEL = 0", *extra]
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


def affected(solver, mode, n):
    """Whether reading or taking in the matrix used to eat into this solver's time."""
    return n >= LARGE and (solver in ("linkern", "ortools") or solver == "lkh" and mode == "free")


def time_to_read(solver, matrix, folder):
    """Seconds of a run of linkern or LKH on this matrix file that hardly searches."""
    if solver == "linkern":
        command = [LINKERN, "-Q", "-R", 0, "-o", folder / "read.tour", matrix]
    else:
        par = folder / "read.par"
        par.write_text(f"PROBLEM_FILE = {matrix}\nRUNS = 1\nSUBGRADIENT = NO\nTOTAL_TIME_LIMIT = 0.001\nTRACE_LEVEL = 0\n")
        command = [LKH, par]
    began = time.monotonic()
    failures = at_once([("0", command)], folder, 120)
    taken = time.monotonic() - began
    if failures or taken >= 120:
        sys.exit(f"measuring the reading time of {solver} failed: {failures}")
    return round(taken, 2)


def time_to_parse(solver, matrix, folder):
    """Seconds until linkern or LKH has read this matrix file, and no work on the tour."""
    import million  # it imports this module

    if solver == "linkern":  # its first line after reading, unbuffered by stdbuf
        command, said = ["stdbuf", "-oL", LINKERN, "-o", folder / "read.tour", matrix], rb"Using junk-norm"
    else:
        par = folder / "read.par"
        par.write_text(f"PROBLEM_FILE = {matrix}\nTRACE_LEVEL = 1\n")
        command, said = [LKH, par], million.SAID["lkh"]
    return round(million.until_said(command, said, folder, limit=3)[0], 2)


def read_times(n=LARGE):
    """{solver: the longest time to read one of the matrices of n cities}, measured once and kept in a file."""
    kept, taken = (READ_TIMES, time_to_read) if n == LARGE else (PARSE_TIMES, time_to_parse)
    if not kept.exists():
        times = {"linkern": {}, "lkh": {}}
        (WORK / "paths22").mkdir(exist_ok=True)
        with tempfile.TemporaryDirectory(dir=WORK / "paths22") as folder:
            folder = Path(folder)
            for kind in "EC":
                file = instance(kind, n)
                bench.INST = file.parent
                distances = bench.full_matrix(*bench.load(file.stem), np.int64)
                for mode in MODES:
                    write_matrix(folder / "dummy.tsp", add_city(distances, mode))
                    for solver in times:
                        if affected(solver, mode, n):
                            times[solver][f"{kind} {mode}"] = taken(solver, folder / "dummy.tsp", folder)
        kept.write_text(json.dumps(times, indent=1) + "\n")
    return {solver: max(of.values()) for solver, of in json.loads(kept.read_text()).items()}


def measure(solver, file, mode, seconds, seed, matrix_settings=(), reading=None):
    """{"cost": of the best path, "wall": seconds until all had ended}. The cost is None if there is no path in time,
    and then "error" says so if a program failed instead. matrix_settings are for LKH, if it gets a matrix. reading is the
    time to read the matrix, which comes on top for linkern and LKH; it is kept as "read" in the result."""
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    n = len(data)
    (WORK / "paths22").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK / "paths22") as folder:  # not /tmp, which is memory
        folder = Path(folder)
        out = folder / "tour"
        outs, timeout = [out], late(seconds) + (reading or 0)
        if solver == "solve":
            commands = [("0-3", [LIB_RUN, file, mode, seconds, seed, out, 4])]
        elif solver in ("fast-tsp", "ortools"):
            commands = [("0-3" if solver == "fast-tsp" else str(bench.CORE), [sys.executable, __file__, "child", solver, file, mode, seconds, seed, out])]
            timeout = 2 * seconds + 600  # imports and the matrix are not timed, the call is, in the child
        elif solver == "lkh" and mode == "fixed":
            problem = folder / "fixed.tsp"
            problem.write_text(file.read_text().split("EOF")[0].rstrip() + f"\nFIXED_EDGES_SECTION\n1 {n}\n-1\nEOF\n")
            out, command = lkh_parameters(folder, problem, seconds, seed, LKH_COORDINATES)
            outs, commands = [out], [("0-3", command)]
        else:
            problem = folder / "dummy.tsp"
            write_matrix(problem, add_city(bench.full_matrix(data, metric, np.int64), mode))
            if solver == "lkh":
                out, command = lkh_parameters(folder, problem, seconds, seed, list(matrix_settings), reading or 0)
                outs, commands = [out], [("0-3", command)]
            else:
                outs = [folder / f"{copy}.tour" for copy in range(4)]
                commands = [(str(copy), [LINKERN, "-Q", "-s", 10 * seed + copy, "-t", round(0.9 * seconds, 3), "-R", 2_000_000_000, "-o", out, problem])
                            for copy, out in enumerate(outs)]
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
        read = {} if reading is None else {"read": reading}
        return {"cost": min(costs, default=None), "wall": wall, **read, **error}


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
        began = time.perf_counter()
        tour = fast_tsp.find_tour(matrix, duration_seconds=seconds, max_threads=4, seed=seed)
        if time.perf_counter() - began > late(seconds):
            return
    else:
        from ortools.constraint_solver import pywrapcp, routing_enums_pb2 as e

        matrix = bench.full_matrix(data, metric, np.int64)
        if mode == "free":
            matrix = add_city(matrix, mode)
        matrix = shared_rows(matrix)
        ends = ([0], [n - 1]) if mode == "fixed" else ([n], [n])
        manager = pywrapcp.RoutingIndexManager(len(matrix), 1, *ends)
        routing = pywrapcp.RoutingModel(manager)
        routing.SetArcCostEvaluatorOfAllVehicles(routing.RegisterTransitMatrix(matrix))
        began = time.perf_counter()  # taking in the matrix is not charged
        search = pywrapcp.DefaultRoutingSearchParameters()
        search.first_solution_strategy = e.FirstSolutionStrategy.PATH_CHEAPEST_ARC
        search.local_search_metaheuristic = e.LocalSearchMetaheuristic.GUIDED_LOCAL_SEARCH
        search.time_limit.FromMilliseconds(max(1, int(1000 * (seconds - time.perf_counter() + began))))
        found = routing.SolveWithParameters(search)
        if time.perf_counter() - began > late(seconds):
            return
        tour, i = [], routing.Start(0)
        while found and not routing.IsEnd(i):
            tour.append(manager.IndexToNode(i))
            i = found.Value(routing.NextVar(i))
        if found and mode == "fixed":
            tour.append(n - 1)
    Path(out).write_text(" ".join(map(str, tour)))


def instance(kind, n, seed=861):
    """Uniform (E) and clustered (C) cities of the DIMACS challenge generators."""
    file = WORK / "paths22" / f"{kind}{n}.{seed}.tsp"
    if not file.exists():
        file.parent.mkdir(exist_ok=True)
        generator = WORK / "codes" / {"E": "portgen", "C": "portcgen"}[kind]
        text = subprocess.run([generator, str(n), str(seed)], capture_output=True, text=True, check=True).stdout
        file.write_text(text)
    return file


def read(file):
    return [json.loads(line) for line in open(file)] if Path(file).exists() else []


key = lambda one: (one["solver"], one["kind"], one["n"], one["mode"], one["seconds"], one["seed"])


def cells(smoke, size=None):
    """(cities, seconds, kind), of one size or all."""
    for n, budgets in list(BUDGETS.items())[: 1 if smoke else None] if size is None else [(size, BUDGETS[size])]:
        for seconds in budgets[:1] if smoke else budgets:
            for kind in "EC":
                yield n, seconds, kind


def best_settings(runs):
    """{(cities, seconds): name in LKH_MATRIX} with the fewest runs without a path, then the shortest paths."""
    shortest = {}
    for r in runs:
        cell = r["n"], r["seconds"], r["kind"]
        if r["cost"] is not None:
            shortest[cell] = min(shortest.get(cell, r["cost"]), r["cost"])
    scores = {}
    for r in runs:
        missing, excess = scores.setdefault((r["n"], r["seconds"]), {}).get(r["setting"], (0, 0))
        if r["cost"] is None:
            missing += 1
        else:
            excess += r["cost"] / shortest[r["n"], r["seconds"], r["kind"]] - 1
        scores[r["n"], r["seconds"]][r["setting"]] = missing, excess
    return {cell: min(of, key=of.get) for cell, of in scores.items()}


def tune(smoke, reading, size):
    """LKH's settings for matrices, chosen on instances that are not measured (cities of another seed), free ends."""
    file = TUNING.with_stem(TUNING.stem + "-smoke") if smoke else TUNING
    finished = {(r["setting"], r["n"], r["seconds"], r["kind"]) for r in read(file) if done(r) and (r["n"] < LARGE or "read" in r)}
    for n, seconds, kind in cells(smoke, size):
        for setting, extra in LKH_MATRIX.items():
            if (setting, n, seconds, kind) not in finished:
                one = dict(setting=setting, n=n, seconds=seconds, kind=kind)
                one |= measure("lkh", instance(kind, n, 862), "free", seconds, 1, extra, reading[n]["lkh"] if n >= LARGE else None)
                with open(file, "a") as results:
                    print(json.dumps(one), file=results, flush=True)
    runs = {(r["setting"], r["n"], r["seconds"], r["kind"]): r for r in read(file)}  # a repeat replaces a failure
    chosen = best_settings(runs.values())
    print("LKH for matrices:", chosen)
    return chosen


def run(file, smoke, size=None):
    missing = [str(program) for program in (LIB_RUN, LINKERN, LKH) if not program.exists()]
    if missing:
        sys.exit(f"missing: {missing}")
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)  # nothing else may measure or build meanwhile
    reading = {n: read_times(n) | {"ortools": 0} for n, _, _ in cells(smoke, size) if n >= LARGE}
    chosen = tune(smoke, reading, size)
    finished = {key(r) for r in read(file) if done(r) and (not affected(r["solver"], r["mode"], r["n"]) or "read" in r)}
    turn = 0
    for seed in SEEDS[:1] if smoke else SEEDS:
        for n, seconds, kind in cells(smoke, size):
            for mode in MODES:
                turn += 1  # another solver begins each time, so that slow drifts hit all of them
                for solver in SOLVERS[turn % len(SOLVERS) :] + SOLVERS[: turn % len(SOLVERS)]:
                    one = dict(solver=solver, kind=kind, n=n, mode=mode, seconds=seconds, seed=seed)
                    if solver == "ortools" and seed > 1:  # it takes no seed
                        continue
                    if key(one) not in finished:
                        one |= measure(solver, instance(kind, n), mode, seconds, seed, LKH_MATRIX[chosen[n, seconds]],
                                       reading[n][solver] if affected(solver, mode, n) else None)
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
    print("In time: 1.1 times the limit plus 1 s. over 3 GB: did not fit. failed: the program broke down.")
    for n, kept in ((LARGE, READ_TIMES), (10_000, PARSE_TIMES)):
        if kept.exists():
            print(f"With {n:,} cities, reading the matrix is not charged: linkern and LKH (free ends) had that much longer:", read_times(n))
    for mode in MODES:
        print(f"\n{mode} ends\n| Cities | Time | {' | '.join(SOLVERS)} |\n|---|---|{'---|' * len(SOLVERS)}")
        for kind in "EC":
            for n, budgets in BUDGETS.items():
                for seconds in budgets:
                    medians, broken, full = {}, set(), set()  # None: no path
                    for solver in SOLVERS:
                        cell = [r for r in runs if (r["solver"], r["kind"], r["n"], r["mode"], r["seconds"]) == (solver, kind, n, mode, seconds)]
                        costs = [r["cost"] for r in cell]
                        if costs:
                            medians[solver] = None if None in costs else statistics.median(costs)
                        if any(out_of_memory(r) for r in cell):
                            full.add(solver)
                        if not all(map(done, cell)):
                            broken.add(solver)
                    row = ["-" if s not in medians else "failed" if s in broken else "over 3 GB" if s in full and medians[s] is None else "no path" if medians[s] is None else f"{100 * (medians[s] / best[kind, n, mode] - 1):.2f}" for s in SOLVERS]
                    print(f"| {kind}{n} | {seconds:g} s | {' | '.join(row)} |")
    print("\nLongest wall time over the budget, all copies:", {s: max(round(r["wall"] - r["seconds"], 2) for r in runs if r["solver"] == s) for s in {r["solver"] for r in runs}})
    print("Failed runs:", [r for r in runs if "error" in r])


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "child":
        solver, file, mode, seconds, seed, out = rest
        child(solver, Path(file), mode, float(seconds), int(seed), out)
    elif what == "run":
        run(rest[0], rest[1:] == ["smoke"], int(rest[1]) if rest[1:] and rest[1].isdigit() else None)
    else:
        report(rest[0])
