"""Ticket 30: solve against LKH, linkern, fast-tsp and OR-Tools on the road matrix of germany.py. About an hour.

    PYTHON germany_compare.py WORK RESULTS.jsonl [smoke]     (goes on after a stop)

Start it under systemd-run -p MemoryMax=3G -p OOMPolicy=continue. PYTHON is bench/work/venv, and lib-run is built from
the current main. Takes the three benchmark locks itself. WORK is germany.py's.

The rules of tickets 23 and 27: 1, 10 and 60 s, three seeds (OR-Tools takes none and runs once). solve, LKH and linkern are
killed at 1.1 times the limit plus 1 s, a tour from fast-tsp or OR-Tools does not count if the call took longer. Only
parsing the matrix file is not charged (the longest of three readings, from the disk cache, where every run finds it): solve, LKH and linkern are killed that much later, and LKH's own limit is that
much longer (the others' clocks start after reading). Building the matrix for fast-tsp and OR-Tools is not timed. linkern
and fast-tsp get the conversion to twice as many cities, and the stricter one where that gave no valid tour. LKH is ticket
19's setup, with ticket 22's matrix settings chosen on the tuning matrix, which is not measured. Each program has 3 GB.
"""
import fcntl
import json
import os
import subprocess
import sys
import tempfile
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "tsp-solver/bench"))
import numpy as np

import asymmetric
import germany
import million
import paths
from crossing import LIB_RUN, LOCKS, bench
from paths import LINKERN, LKH, LKH_MATRIX, late
from rivals import order as order_in

SOLVERS, STRONG = asymmetric.SOLVERS, asymmetric.STRONG
BUDGETS, SEEDS = [1, 10, 60], [1, 2, 3]
NAMES = ["germany", "germany-tune"]
PARSING = ["solve", "lkh", "linkern"]  # those that read a file on their own clock
TUNING = HERE / "results/germany30-lkh-settings.jsonl"
READ_TIMES = HERE / "results/germany30-read-times.json"


def matrix_of(folder, name):
    """Mapped from the disk, so that the harness does not keep it in memory."""
    return np.load(folder / f"{name}.npy", mmap_mode="r")


def write_tsplib(file, kind, form, n, rows):
    part = file.with_name(file.name + ".part")
    with open(part, "w") as out:
        out.write(f"NAME: x\nTYPE: {kind}\nDIMENSION: {n}\nEDGE_WEIGHT_TYPE: EXPLICIT\nEDGE_WEIGHT_FORMAT: {form}\nEDGE_WEIGHT_SECTION\n")
        for row in rows:
            out.write(" ".join(map(str, row.tolist())) + "\n")
        out.write("EOF\n")
    part.replace(file)  # a stop must not leave half a file for later runs


def file_of(folder, name, solver):
    """The file this solver reads, written on first use."""
    matrix_file = folder / f"{name}.mat"
    if solver == "solve":
        return matrix_file
    strong = solver.endswith("strong")
    suffix = ".atsp" if solver == "lkh" else f"-2n{'-strong' if strong else ''}.tsp"
    file = folder / (name + suffix)
    if not file.exists():
        matrix = matrix_of(folder, name)
        n = len(matrix)
        if solver == "lkh":
            write_tsplib(file, "ATSP", "FULL_MATRIX", n, matrix)
        else:  # linkern adds up a whole tour in 32 bits.
            rows = germany.converted(matrix, (2**31 - 1) // n, strong)
            write_tsplib(file, "TSP", "LOWER_DIAG_ROW", 2 * n, (row[: i + 1] for i, row in enumerate(rows)))
    return file


def cached(file):
    """Reads the file, so that it comes from memory: a read from the disk would add to the time that parsing takes."""
    with open(file, "rb") as data:
        while data.read(1 << 24):
            pass
    return file


def read_times(folder):
    """{solver: seconds to parse the measured matrix}, the longest of three, measured once and kept in READ_TIMES."""
    times = json.loads(READ_TIMES.read_text()) if READ_TIMES.exists() else {}
    for solver in PARSING:
        if solver not in times:
            file = cached(file_of(folder, "germany", solver))
            with tempfile.TemporaryDirectory(dir=folder) as scratch:
                scratch = Path(scratch)
                if solver == "solve":
                    command, said = [LIB_RUN, file, "tour", 1, 1, scratch / "out", 4], rb"read\n"
                elif solver == "linkern":  # its first line after reading, unbuffered by stdbuf
                    command, said = ["stdbuf", "-oL", LINKERN, "-o", scratch / "read.tour", file], rb"Using junk-norm"
                else:
                    (scratch / "read.par").write_text(f"PROBLEM_FILE = {file}\nTRACE_LEVEL = 1\n")
                    command, said = [LKH, scratch / "read.par"], million.SAID["lkh"]
                times[solver] = round(max(million.until_said(command, said, scratch, limit=3)[0] for _ in range(3)), 2)
            READ_TIMES.write_text(json.dumps(times, indent=1) + "\n")
    return times


def child(solver, folder, name, seconds, seed, out):
    """fast-tsp and OR-Tools, in a process of their own. Building the matrix is not timed, in their favour."""
    matrix = matrix_of(folder, name)
    n = len(matrix)
    if solver.startswith("fast-tsp"):
        import fast_tsp

        doubled = np.empty((2 * n, 2 * n), dtype=np.uint16)
        for i, row in enumerate(germany.converted(matrix, strong=solver.endswith("strong"))):
            doubled[i] = row
        began = time.perf_counter()
        tour = fast_tsp.find_tour(doubled, duration_seconds=seconds, max_threads=4, seed=seed)
        wall = time.perf_counter() - began
        try:
            tour = asymmetric.back(tour)
        except ValueError:  # a city parted from itself: no tour, and nothing broke down
            return
    else:
        from ortools.constraint_solver import pywrapcp, routing_enums_pb2 as e

        rows = paths.shared_rows(matrix)  # as in ticket 27: one int object per duration, not per entry
        manager = pywrapcp.RoutingIndexManager(n, 1, 0)
        routing = pywrapcp.RoutingModel(manager)
        routing.SetArcCostEvaluatorOfAllVehicles(routing.RegisterTransitMatrix(rows))
        del rows
        began = time.perf_counter()  # taking in the matrix is not charged
        search = pywrapcp.DefaultRoutingSearchParameters()
        search.first_solution_strategy = e.FirstSolutionStrategy.PATH_CHEAPEST_ARC
        search.local_search_metaheuristic = e.LocalSearchMetaheuristic.GUIDED_LOCAL_SEARCH
        search.time_limit.FromMilliseconds(max(1, int(1000 * (seconds - time.perf_counter() + began))))
        found = routing.SolveWithParameters(search)
        wall = time.perf_counter() - began
        tour, i = [], routing.Start(0)
        while found and not routing.IsEnd(i):
            tour.append(manager.IndexToNode(i))
            i = found.Value(routing.NextVar(i))
    if wall <= late(seconds):
        Path(out).write_text(" ".join(map(str, tour)))


def measure(solver, folder, name, seconds, seed, reading, lkh_settings=()):
    """{"cost": of the best tour, "wall": seconds until all had ended}. The cost is None if there is no tour in time,
    and then "error" says so if a program failed or ran out of memory."""
    matrix = matrix_of(folder, name)
    base = solver.removesuffix("-strong")
    parse = reading.get(base, 0)
    with tempfile.TemporaryDirectory(dir=folder) as scratch:  # not /tmp, which is memory
        scratch = Path(scratch)
        out = scratch / "tour"
        outs, timeout = [out], late(seconds) + parse
        if solver == "solve":
            commands = [("0-3", [LIB_RUN, cached(file_of(folder, name, solver)), "tour", seconds, seed, out, 4])]
        elif solver == "lkh":
            out, command = paths.lkh_parameters(scratch, cached(file_of(folder, name, solver)), seconds, seed, list(lkh_settings), parse)
            outs, commands = [out], [("0-3", command)]
        elif base == "linkern":  # one core each, the best tour counts
            file = cached(file_of(folder, name, solver))
            outs = [scratch / f"{copy}.tour" for copy in range(4)]
            commands = [(str(copy), [LINKERN, "-Q", "-s", 10 * seed + copy, "-t", round(0.9 * seconds, 3), "-R", 2_000_000_000, "-o", out, file])
                        for copy, out in enumerate(outs)]
        else:
            core = "0-3" if base == "fast-tsp" else str(bench.CORE)
            commands = [(core, [sys.executable, Path(__file__).resolve(), "child", solver, folder, name, seconds, seed, out])]
            timeout = 2 * seconds + 600  # imports and the matrix are not timed, the call is, in the child
        began = time.monotonic()
        failures = paths.at_once(commands, scratch, timeout)
        wall = round(time.monotonic() - began, 2)
        costs = []
        for out in outs:
            try:
                order = order_in(base, out)
                costs.append(bench.score(matrix, "ATSP", asymmetric.back(order) if base == "linkern" else order))
            except (OSError, ValueError, IndexError):  # no tour, a half written one, or a city parted from itself
                pass
        error = {"error": failures[0]} if failures and not costs else {}
        return {"cost": min(costs, default=None), "wall": wall, **error}


def tune(folder, budgets, reading, file):
    """{(cities, seconds): name in LKH_MATRIX}, chosen on the matrix that is not measured."""
    n = len(matrix_of(folder, "germany"))
    tuned = {(r["setting"], r["seconds"]) for r in paths.read(file) if paths.done(r)}
    for seconds in budgets:
        for setting, extra in LKH_MATRIX.items():
            if (setting, seconds) not in tuned:
                one = dict(setting=setting, n=n, kind="tune", seconds=seconds)
                one |= measure("lkh", folder, "germany-tune", seconds, 1, reading, extra)
                print(setting, seconds, one["cost"], one.get("error", "")[:200], file=sys.stderr, flush=True)
                with open(file, "a") as results:
                    print(json.dumps(one), file=results, flush=True)
    runs = {(r["setting"], r["seconds"]): r for r in paths.read(file)}  # a repeat replaces a failure
    chosen = paths.best_settings(runs.values())
    print("LKH for the matrix:", chosen)
    return chosen


def main(work, file, smoke):
    missing = [str(program) for program in (LIB_RUN, LINKERN, LKH) if not program.exists()]
    if missing:
        sys.exit(f"missing: {missing}")
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)  # nothing else may measure or build meanwhile
    folder = work / "matrix"
    for name in NAMES:
        if not (folder / f"{name}.npy").exists():
            np.save(folder / f"{name}.npy", germany.load(folder / f"{name}.mat")[0].astype(np.int32))
    # The converted files are written before the load is looked at.
    for solver in ("lkh", "linkern"):
        file_of(folder, "germany", solver)
    file_of(folder, "germany-tune", "lkh")
    while max(os.getloadavg()[:2]) >= 1.5:
        time.sleep(30)
    budgets, seeds, tuning = BUDGETS, SEEDS, TUNING
    if smoke:
        budgets, seeds, tuning = [1], [1], TUNING.with_stem(TUNING.stem + "-smoke")
    reading = read_times(folder)
    print("Seconds to parse the matrix file:", reading, file=sys.stderr)
    chosen = tune(folder, budgets, reading, tuning)
    n = len(matrix_of(folder, "germany"))
    done = {(r["solver"], r["seconds"], r["seed"]): r for r in paths.read(file)}
    turn = 0
    for seed in seeds:
        for seconds in budgets:
            turn += 1  # another solver begins each time, so that slow drifts hit all of them
            first = turn % len(SOLVERS)
            for solver in SOLVERS[first:] + SOLVERS[:first] + STRONG:  # the strict ones after the loose ones
                key = solver, seconds, seed
                if solver in STRONG and done[solver.removesuffix("-strong"), seconds, seed]["cost"] is not None:
                    continue
                if key in done and paths.done(done[key]) or solver == "or-tools" and seed > 1:
                    continue
                done[key] = one = dict(solver=solver, seconds=seconds, seed=seed,
                                       **measure(solver, folder, "germany", seconds, seed, reading, LKH_MATRIX[chosen[n, seconds]]))
                print(*key, one["cost"], f"{one['wall']} s", one.get("error", "")[:300], file=sys.stderr, flush=True)
                with open(file, "a") as results:
                    print(json.dumps(one), file=results, flush=True)
    report(done, n, budgets, reading, chosen)


def report(done, n, budgets, reading, chosen):
    every = SOLVERS + STRONG
    cost, strict = asymmetric.filled({(solver, f"{n} places", seconds, seed): one["cost"]
                                      for (solver, seconds, seed), one in sorted(done.items(), key=lambda item: every.index(item[0][0]))})
    broken = [(solver, f"{n} places", seconds, seed) for (solver, seconds, seed), one in done.items() if not paths.done(one)]
    print(asymmetric.table(cost, [f"{n} places"], budgets, {}, broken))
    print("\nOut of memory (3 GB):", [key for key, one in done.items() if paths.out_of_memory(one)])
    print("Runs from the strict conversion:", strict)
    print("Seconds to parse the matrix file, not charged:", reading)
    print("LKH settings:", {f"{seconds} s": setting for (_, seconds), setting in chosen.items()})
    print("Longest wall time over the budget:",
          {s: max(round(r["wall"] - r["seconds"], 2) for r in done.values() if r["solver"] == s) for s in every if any(r["solver"] == s for r in done.values())})


if __name__ == "__main__":
    if sys.argv[1] == "child":
        solver, folder, name, seconds, seed, out = sys.argv[2:]
        child(solver, Path(folder), name, int(seconds), int(seed), out)
    else:
        work, file, *smoke = sys.argv[1:]
        main(Path(work).resolve(), Path(file).resolve(), bool(smoke))
