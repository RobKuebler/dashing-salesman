"""Ticket 22: paths, solve against fast-tsp, linkern, LKH, OR-Tools, GA-EAX and cuOpt on the same cities and times.
About 4 hours.

usage: PYTHON paths.py prepare                      (builds GA-EAX into work/paths22/ga-eax)
       PYTHON paths.py run RESULTS.jsonl [smoke]   (goes on after a stop: finished runs are skipped, failed ones repeated)
       PYTHON paths.py report RESULTS.jsonl

Start it under systemd-run -p MemoryMax=3G -p OOMPolicy=continue: each solver run gets its own 3 GB, this program too.

PYTHON is bench/work/venv (fast-tsp, ortools, numpy), and lib-run is built from the current main. cuOpt runs in its
own venv. eax_compare.py (ticket 20) and cuopt_compare.py (ticket 21) have to be in this folder.
`fixed` leads from the first to the last city, `free` may begin and end anywhere.

solve takes paths itself, and OR-Tools takes fixed ends. For free ends it and the others get a dummy city, which costs
nothing from all cities. For fixed ends, the others get one more city that is free from the two ends and costs more than
any way between two cities from all others. LKH can also lock an edge, so it gets the coordinates and a locked edge
between the two ends instead.
linkern, LKH and GA-EAX use one core, so four copies run at once and the best path counts.
GA-EAX only takes coordinates, so its copy here also reads a matrix. It runs with each of ticket 20's settings, and the
report takes the best one for each instance and time. cuOpt runs on the GPU, so voxtype is stopped during the runs.
A solver without a path in time is a result, "no path" in the table: nobody gets extra time or another try. GA-EAX's
clock includes reading the matrix. linkern and LKH are killed at twice the time plus 5 s, and a path from fast-tsp,
OR-Tools or cuOpt does not count if the call took more than twice the time.
"""
import contextlib
import fcntl
import json
import os
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tsp-solver/bench"))
import cuopt_compare
import eax_compare
import fast_tsp_cores
import gate
import numpy as np
from crossing import LIB_RUN, LOCKS, WORK, bench
from rivals import order as order_in

LINKERN = WORK / "concorde/concorde/LINKERN/linkern"
LKH = WORK / "lkh/LKH-2.0.11/LKH"  # ticket 19 picks the strongest setup: change this and lkh_settings
EAX = WORK / "paths22/ga-eax"
CUOPT_PYTHON = Path.home() / ".cache/dashing-salesman-cuopt-venv/bin/python"
MODES = ["fixed", "free"]
SOLVERS = ["solve", "fast-tsp", "linkern", "lkh", "lkh-large", "ortools", "cuopt", *eax_compare.NAMES]
BUDGETS, SEEDS = {200: [0.2, 1], 1000: [1, 10], 5000: [1, 10, 60]}, [1, 2, 3]  # seconds by number of cities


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
    file.write_text(f"NAME : x\nTYPE : TSP\nDIMENSION : {len(matrix)}\nEDGE_WEIGHT_TYPE : EXPLICIT\n"  # GA-EAX wants the spaces
                    f"EDGE_WEIGHT_FORMAT : LOWER_DIAG_ROW\nEDGE_WEIGHT_SECTION\n{rows}\nEOF\n")


def build_eax(folder):
    """Ticket 20's GA-EAX (it writes every new best tour at once), whose normal version also reads a matrix."""
    eax_compare.build_eax(folder)
    work = folder / "normal"
    source = work / "evaluator.cpp"
    eax_compare.change(source, 'if( strcmp( word, "DIMENSION" ) == 0 ){',
                       'if( strcmp( word, "EDGE_WEIGHT_SECTION" ) == 0 ) break;\n    if( strcmp( word, "DIMENSION" ) == 0 ){')
    eax_compare.change(source, 'if( strcmp( word, "NODE_COORD_SECTION" ) != 0 ){',
                       'if( strcmp( word, "NODE_COORD_SECTION" ) != 0 && strcmp( word, "EDGE_WEIGHT_SECTION" ) != 0 ){')
    # A matrix has no coordinates to read. The file is still open, right before its numbers.
    head, tail = source.read_text().split("int xi, yi;", 1)
    tail = tail.replace("i < Ncity", "i < ( strcmp( type, \"EXPLICIT\" ) == 0 ? 0 : Ncity )", 1)
    tail = tail.replace("fclose(fp);", "if( strcmp( type, \"EXPLICIT\" ) != 0 ) fclose(fp);", 1)
    source.write_text(head + "int xi, yi;" + tail)
    eax_compare.change(source, 'if( strcmp( type, "EUC_2D" ) == 0  ) {', """if( strcmp( type, "EXPLICIT" ) == 0 ) {
    for( int i = 0; i < Ncity; ++i )
      for( int j = 0; j <= i; ++j ) {
        if( fscanf( fp, "%d", &n ) != 1 ) exit( 1 );
        fEdgeDis[ i ][ j ] = fEdgeDis[ j ][ i ] = n;
      }
    fclose( fp );
  }
  else if( strcmp( type, "EUC_2D" ) == 0  ) {""")
    sources = [f"{name}.cpp" for name in "main env cross evaluator indi rand kopt sort".split()]
    subprocess.run(["g++", "-o", "jikken", "-O3", "-w", *sources, "-lm"], cwd=work, check=True)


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


def limited(cores, command, memory="3G"):
    return ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={memory}", "-p", "MemorySwapMax=0", "taskset", "-c", cores, *map(str, command)]


def at_once(commands, folder, timeout):
    """Runs (cores, command) pairs, or triples with a memory limit, side by side and kills what is not done in time. Returns what went wrong with those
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


def order_of(solver, out):
    if solver.startswith("eax"):  # "N length", then the cities from 1
        return [int(city) - 1 for city in out.read_text().split()[2:]]
    return order_in(solver, out)


def eax_at_once(solver, problem, seconds, seed, folder):
    """Four copies of GA-EAX, killed when the time is up: the best tour of each is on disk by then."""
    population, kids = map(int, solver.split()[1].split("/"))
    seeds = [10 * seed + copy for copy in range(4)]
    running = [eax_compare.start_eax(EAX / "normal", problem, population, kids, s, core, folder) for core, s in enumerate(seeds)]
    time.sleep(seconds)
    # GA-EAX also ends with exit code 0 when it cannot read the instance.
    failures = [f"exit {code} without a tour" for process, s in zip(running, seeds) if (code := process.poll()) is not None and not (folder / f"tour{s}").exists()]
    for process in running:
        process.kill()
        process.wait()
    return [folder / f"tour{s}" for s in seeds], failures


def measure(solver, file, mode, seconds, seed):
    """{"cost": of the best path, "wall": seconds until all had ended}. The cost is None if there is no path by twice
    the time (plus what reading and building take), and then "error" says so if a program failed instead."""
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    n = len(data)
    (WORK / "paths22").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK / "paths22") as folder:  # not /tmp, which is memory
        folder = Path(folder)
        began = None
        if solver.startswith("eax"):
            problem = folder / "dummy.tsp"
            write_matrix(problem, add_city(bench.full_matrix(data, metric, np.int64), mode))
            began = time.monotonic()
            outs, failures = eax_at_once(solver, problem, seconds, seed, folder)
        elif solver in ("solve", "fast-tsp", "ortools", "cuopt"):
            out = folder / "tour"
            if solver == "solve":
                commands = [("0-3", [LIB_RUN, file, mode, seconds, seed, out, 4])]
            elif solver == "cuopt":
                # -E: a PYTHONPATH for the other venv would break it
                command = [CUOPT_PYTHON, "-E", __file__, "child", solver, file, mode, seconds, seed, out]
                commands = [(f"0-{os.cpu_count() - 1}", ["choom", "-n", "1000", "--", *command], cuopt_compare.MEMORY)]
            else:
                commands = [("0-3" if solver == "fast-tsp" else str(bench.CORE), [sys.executable, __file__, "child", solver, file, mode, seconds, seed, out])]
            outs, timeout = [out], 2 * seconds + (180 if solver == "cuopt" else 60)  # untimed imports, matrix, GPU start
        else:
            timeout = 2 * seconds + 5
            native = solver.startswith("lkh") and mode == "fixed"
            if native:
                problem = folder / "fixed.tsp"
                problem.write_text(file.read_text().split("EOF")[0].rstrip() + f"\nFIXED_EDGES_SECTION\n1 {n}\n-1\nEOF\n")
            else:
                problem = folder / "dummy.tsp"
                write_matrix(problem, add_city(bench.full_matrix(data, metric, np.int64), mode))
            outs, commands = [], []
            for copy in range(4):
                if solver == "linkern":
                    out = folder / f"{copy}.tour"
                    command = [LINKERN, "-Q", "-s", 10 * seed + copy, "-t", seconds, "-R", 2_000_000_000, "-o", out, problem]
                else:
                    out, command = lkh_parameters(folder, str(copy), problem, seconds, 10 * seed + copy, lkh_settings(solver, not native))
                outs.append(out)
                commands.append((str(copy), command))
        if began is None:
            began = time.monotonic()
            failures = at_once(commands, folder, timeout)
        wall = round(time.monotonic() - began, 2)
        costs = []
        for out in outs:
            try:
                order = order_of(solver, out)
                if solver in ("solve", "ortools") and n not in order:  # they wrote the path itself
                    costs.append(gate.cost_of(data, metric, order, mode))
                else:
                    costs.append(cost_of(data, order, mode))
            except (OSError, ValueError, IndexError):  # no tour, a half written one, or wrong ends
                pass
        error = {"error": failures[0]} if failures and not costs else {}
        return {"cost": min(costs, default=None), "wall": wall, **error}


def child(solver, file, mode, seconds, seed, out):
    """fast-tsp, OR-Tools and cuOpt, in a process of their own. Building the matrix is not timed, in their favour."""
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    n = len(data)
    if solver == "cuopt":
        from cuopt import routing

        def cuopt(matrix, limit):
            model = routing.DataModel(len(matrix), 1)
            model.add_cost_matrix(matrix)
            settings = routing.SolverSettings()
            settings.set_time_limit(limit)
            began = time.perf_counter()
            answer = routing.Solve(model, settings)
            wall = time.perf_counter() - began
            if answer.get_status() not in (0, routing.SolutionStatus.SUCCESS):
                print(answer.get_message(), answer.get_error_message(), file=sys.stderr)
                return None, wall  # no route within the time
            return answer.get_route()["location"].to_arrow().to_pylist(), wall

        xy = np.random.default_rng(1).random((20, 2)) * 1000
        cuopt(cuopt_compare.matrix(xy, "EUC_2D"), 1)  # starts the GPU
        route, wall = cuopt(add_city(bench.full_matrix(data, metric, np.int64), mode).astype(np.float32), seconds)
        if route is None or wall > 2 * seconds:
            return
        tour = cuopt_compare.tour(route)
    elif solver == "fast-tsp":
        import fast_tsp

        if mode == "fixed":  # It only takes distances up to 65,535, also to the added city, so half of that for the cities.
            fast_tsp_cores.LARGEST = np.iinfo(np.uint16).max // 2 - 2
        matrix = add_city(fast_tsp_cores.matrix(data, metric).astype(np.int64), mode).astype(np.uint16)
        began = time.perf_counter()
        tour = fast_tsp.find_tour(matrix, duration_seconds=seconds, max_threads=4, seed=seed)
        if time.perf_counter() - began > 2 * seconds:
            return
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
        if time.perf_counter() - began > 2 * seconds:
            return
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


@contextlib.contextmanager
def without_voxtype():
    """It holds 1.5 of the 4 GB of the GPU. The user agreed on 2026-12-31 to stopping it for this run."""
    active = subprocess.run(["systemctl", "--user", "is-active", "-q", "voxtype"]).returncode == 0
    if active:
        subprocess.run(["systemctl", "--user", "stop", "voxtype"], check=True)
    try:
        yield
    finally:
        if active:
            subprocess.run(["systemctl", "--user", "start", "voxtype"], check=True)


def run(file, smoke):
    missing = [str(program) for program in (LIB_RUN, LINKERN, LKH, EAX / "normal/jikken", CUOPT_PYTHON) if not program.exists()]
    if missing:
        sys.exit(f"missing: {missing}")
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)  # nothing else may measure or build meanwhile
    with without_voxtype():
        if (used := int(cuopt_compare.gpu("memory.used"))) > 200:
            sys.exit(f"Others hold {used} MiB of GPU memory (voxtype?), which cuOpt would miss. Stop them first.")
        finished = {key(one) for one in read(file) if "error" not in one}
        turn = 0
        for seed in SEEDS[:1] if smoke else SEEDS:
            for n, budgets in list(BUDGETS.items())[: 1 if smoke else None]:
                for seconds in budgets[:1] if smoke else budgets:
                    for kind in "EC":
                        for mode in MODES:
                            turn += 1  # another solver begins each time, so that slow drifts hit all of them
                            for solver in SOLVERS[turn % len(SOLVERS) :] + SOLVERS[: turn % len(SOLVERS)]:
                                one = dict(solver=solver, kind=kind, n=n, mode=mode, seconds=seconds, seed=seed)
                                if solver == "ortools" and seed > 1:  # it takes no seed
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
    columns = [s for s in SOLVERS if s not in eax_compare.NAMES] + ["GA-EAX, best setting"]
    print("Median percent above the best path of any run. no path: at least one seed had none in time.")
    print("In time: killed at twice the time plus 5 s, or a call of at most twice the time. failed: the program broke down.")
    for mode in MODES:
        print(f"\n{mode} ends\n| Cities | Time | {' | '.join(columns)} |\n|---|---|{'---|' * len(columns)}")
        for kind in "EC":
            for n, budgets in BUDGETS.items():
                for seconds in budgets:
                    medians, broken = {}, set()  # None: no path
                    for solver in SOLVERS:
                        cell = [r for r in runs if (r["solver"], r["kind"], r["n"], r["mode"], r["seconds"]) == (solver, kind, n, mode, seconds)]
                        costs = [r["cost"] for r in cell]
                        if costs:
                            medians[solver] = None if None in costs else statistics.median(costs)
                        if any("error" in r for r in cell):
                            broken.add(solver)
                    eax = [s for s in eax_compare.NAMES if s in medians]
                    if eax:
                        medians[columns[-1]] = min((medians[s] for s in eax if medians[s] is not None), default=None)
                    cells = ["-" if s not in medians else "failed" if s in broken else "no path" if medians[s] is None else f"{100 * (medians[s] / best[kind, n, mode] - 1):.2f}" for s in columns]
                    print(f"| {kind}{n} | {seconds:g} s | {' | '.join(cells)} |")
    print("\nLongest wall time over the budget, all copies:", {s: max(round(r["wall"] - r["seconds"], 2) for r in runs if r["solver"] == s) for s in {r["solver"] for r in runs}})
    print("Failed runs:", [r for r in runs if "error" in r])


if __name__ == "__main__":
    what, *rest = sys.argv[1:]
    if what == "child":
        solver, file, mode, seconds, seed, out = rest
        child(solver, Path(file), mode, float(seconds), int(seed), out)
    elif what == "prepare":
        held = [open(lock, "a") for lock in LOCKS]
        for lock in held:
            fcntl.flock(lock, fcntl.LOCK_EX)
        build_eax(EAX)
    elif what == "run":
        run(rest[0], rest[1:] == ["smoke"])
    else:
        report(rest[0])
