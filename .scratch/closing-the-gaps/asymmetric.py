"""Ticket 23: solve against other solvers on the asymmetric matrices of the performance page.

    PYTHON asymmetric.py RESULTS.jsonl [SEEDS SECONDS,... INSTANCE,... SOLVER,...]      (goes on after a stop)

PYTHON needs numpy, fast-tsp and ortools (work/venv); cuOpt has its own. lib-run has to be built (cargo build
--release). Takes the three benchmark locks itself. linkern and fast-tsp only do symmetric matrices, so they get the
usual conversion to twice as many cities. Prints percent above the best tour anyone found, median over the seeds.
"""
import fcntl
import json
import statistics
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np

import crossing
import rivals
from crossing import bench

HERE = Path(__file__).resolve().parent
FILES = crossing.WORK / "t23"
CUOPT_PYTHON = Path.home() / ".cache/dashing-salesman-cuopt-venv/bin/python"
INSTANCES = bench.ASYM + ["stilt1000.20"]  # stilt is the crane of the performance page
SOLVERS = ["solve", "lkh", "linkern", "fast-tsp", "or-tools", "cuopt"]
# Ticket 19 picks LKH's setup: change it in rivals.command and here how many copies run at once.
LKH_COPIES = 4
COPIES = {"lkh": LKH_COPIES, "linkern": 4}  # one core each, the best tour counts


def convert(costs, largest=65535):
    """The symmetric matrix of 2n cities: i is where a tour arrives at city i, n + i where it leaves."""
    n = len(costs)
    off = np.where(np.eye(n, dtype=bool), 0, costs)
    top = int(off.max())
    scaled = min(top, largest // 6)
    arcs = 2 * scaled + np.rint(off * (scaled / top)).astype(np.int64)
    out = np.full((2 * n, 2 * n), 6 * scaled, dtype=np.int64)
    out[n:, :n] = arcs
    out[:n, n:] = arcs.T
    out[np.arange(n), np.arange(n) + n] = out[np.arange(n) + n, np.arange(n)] = 0
    np.fill_diagonal(out, 0)
    return out


def back(tour):
    """The directed tour in a tour of the converted matrix."""
    n = len(tour) // 2
    start = tour.index(0)
    tour = tour[start:] + tour[:start]
    if tour[1] != n:
        tour = tour[:1] + tour[:0:-1]
    arrive, leave = tour[0::2], tour[1::2]
    if any(a >= n or b != a + n for a, b in zip(arrive, leave)):
        raise ValueError("the tour parts a city from itself")
    return arrive


def table(cost, names, budgets, reference):
    solvers = list(dict.fromkeys(key[0] for key in cost))
    lines = ["| Instance | Best known | Time | " + " | ".join(solvers) + " |", "|---|---|---|" + "---|" * len(solvers)]
    for name in names:
        best = min([c for key, c in cost.items() if key[1] == name and c is not None] + [reference.get(name, float("inf"))])
        for seconds in budgets:
            row = []
            for solver in solvers:
                found = [c for key, c in cost.items() if key[:3] == (solver, name, seconds)]
                bad = not found or None in found
                row.append("no tour" if bad else f"{statistics.median(100 * (c / best - 1) for c in found):.3f}")
            lines.append(f"| {name} | {best} | {seconds:g} s | " + " | ".join(row) + " |")
    return "\n".join(lines)


def files(name, costs):
    """The instance as LKH reads it and, converted, as linkern does."""
    FILES.mkdir(exist_ok=True)
    native, doubled = FILES / f"{name}.atsp", FILES / f"{name}-2n.tsp"
    head = lambda kind, n, form: (f"NAME: x\nTYPE: {kind}\nDIMENSION: {n}\nEDGE_WEIGHT_TYPE: EXPLICIT\n"
                                  f"EDGE_WEIGHT_FORMAT: {form}\nEDGE_WEIGHT_SECTION\n")
    if not native.exists():
        rows = "\n".join(" ".join(map(str, row)) for row in costs.tolist())
        native.write_text(head("ATSP", len(costs), "FULL_MATRIX") + rows + "\nEOF\n")
    if not doubled.exists():
        # linkern adds up a whole tour in 32 bits.
        symmetric = convert(costs, (2**31 - 1) // len(costs))
        rows = "\n".join(" ".join(map(str, row[: i + 1])) for i, row in enumerate(symmetric.tolist()))
        doubled.write_text(head("TSP", len(symmetric), "LOWER_DIAG_ROW") + rows + "\nEOF\n")
    return native, doubled


def command(solver, name, seconds, seed, folder):
    native, doubled = FILES / f"{name}.atsp", FILES / f"{name}-2n.tsp"
    out = folder / f"tour{seed}"
    if solver == "solve":
        return out, [crossing.LIB_RUN, crossing.WORK / "inst" / f"{name}.mat", "tour", seconds, seed, out, 4]
    if solver in ("lkh", "linkern"):
        return rivals.command(solver, native if solver == "lkh" else doubled, seconds, seed, folder, 4)
    python = CUOPT_PYTHON if solver == "cuopt" else sys.executable
    return out, [python, Path(__file__).resolve(), "child", solver, name, seconds, seed, out]


def child(solver, name, seconds, seed, out):
    bench.INST = crossing.WORK / "inst"
    if solver == "or-tools":
        bench.child("ortools", name, seconds, seed, out)
        Path(out).write_text(" ".join(map(str, json.loads(Path(out).read_text())["tour"])))
        return
    costs, _ = bench.load(name)
    if solver == "fast-tsp":
        import fast_tsp
        matrix = convert(costs).astype(np.uint16)
        tour = back(fast_tsp.find_tour(matrix, duration_seconds=seconds, max_threads=4, seed=seed))
    else:
        import cudf
        from cuopt import routing
        model = routing.DataModel(len(costs), 1)
        model.add_cost_matrix(cudf.DataFrame(costs.astype(np.float32)))
        settings = routing.SolverSettings()
        settings.set_time_limit(seconds)
        solution = routing.Solve(model, settings)
        assert solution.get_status() == 0, solution.get_message()
        tour = list(dict.fromkeys(solution.get_route()["location"].to_arrow().to_pylist()))
    Path(out).write_text(" ".join(map(str, tour)))


def order(solver, out):
    if solver == "linkern":
        return back(rivals.order(solver, out))
    return rivals.order(solver, out)


def measure(solver, name, seconds, seed):
    """The cost of the best tour, or None if there is none by twice the time and half a minute."""
    bench.INST = crossing.WORK / "inst"
    data = bench.load(name)
    files(name, data[0])
    copies = COPIES.get(solver, 1)
    with tempfile.TemporaryDirectory(dir=FILES) as folder:
        runs = [command(solver, name, seconds, 10 * seed + copy, Path(folder)) for copy in range(copies)]
        limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0"]
        running = []
        for core, (_, run) in enumerate(runs):
            pin = ["taskset", "-c", str(core) if copies > 1 else "2" if solver == "or-tools" else "0-3"]
            log = open(Path(folder) / f"log{core}", "w")
            running.append(subprocess.Popen([*limit, *pin, *map(str, run)], cwd=folder, stdin=subprocess.DEVNULL, stdout=log, stderr=log))
        for process in running:
            try:
                process.wait(2 * seconds + 30)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()
        costs = []
        for core, (out, _) in enumerate(runs):
            try:
                costs.append(bench.score(*data, order(solver, out)))
            except (OSError, ValueError, IndexError) as error:
                tail = (Path(folder) / f"log{core}").read_text()[-1000:]
                with open(FILES / "errors.log", "a") as errors:
                    print(solver, name, seconds, seed, error, tail, file=errors)
        return min(costs, default=None)


def main():
    file, *rest = sys.argv[1:]
    seeds, budgets, names, solvers = rest + ["3", "1,10,60", ",".join(INSTANCES), ",".join(SOLVERS)][len(rest):]
    budgets = [int(b) for b in budgets.split(",")]
    names, solvers = names.split(","), solvers.split(",")
    held = [open(lock, "a") for lock in crossing.LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)
    cost = {}
    if Path(file).exists():
        cost = {(r["solver"], r["name"], r["seconds"], r["seed"]): r["cost"] for r in map(json.loads, open(file))}
    for seed in range(1, int(seeds) + 1):
        for seconds in budgets:
            for name in names:
                for solver in solvers:
                    # OR-Tools takes no seed: once is enough.
                    if (solver, name, seconds, seed) in cost or solver == "or-tools" and seed > 1:
                        continue
                    cost[solver, name, seconds, seed] = found = measure(solver, name, seconds, seed)
                    print(solver, name, seconds, seed, found, file=sys.stderr, flush=True)
                    with open(file, "a") as results:
                        print(json.dumps(dict(solver=solver, name=name, seconds=seconds, seed=seed, cost=found)), file=results)
    print(table(cost, names, budgets, bench.REF))


if __name__ == "__main__":
    if sys.argv[1] == "child":
        solver, name, seconds, seed, out = sys.argv[2:]
        child(solver, name, int(seconds), int(seed), out)
    else:
        main()
