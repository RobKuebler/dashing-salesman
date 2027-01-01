"""Ticket 23: solve against other solvers on the asymmetric matrices of the performance page. About 3.5 hours.

    PYTHON asymmetric.py RESULTS.jsonl [smoke]      (goes on after a stop; runs where a program broke down are repeated)

PYTHON needs numpy, fast-tsp and ortools (work/venv). lib-run has to be built (cargo build --release). Takes the three
benchmark locks itself. linkern and fast-tsp only do symmetric matrices, so they get the usual conversion to twice as
many cities. LKH is ticket 19's setup (3.0.15, four threads and runs); its Delaunay candidates need coordinates, so it
first tries ticket 22's matrix settings on generated instances that are not measured and takes, for every size and time,
the best. As in ticket 19, solve, linkern and LKH are killed at 1.1 times the limit plus 1 s. A solver without a tour in
time is a result, "no tour" in the table. Prints percent above the best tour anyone found, median over the seeds.
"""
import fcntl
import json
import statistics
import subprocess
import sys
import tempfile
import time
from importlib.util import find_spec
from pathlib import Path

import numpy as np

import paths
from crossing import LIB_RUN, LOCKS, WORK, bench
from paths import LINKERN, LKH, LKH_MATRIX, late
from rivals import order as order_in

HERE = Path(__file__).resolve().parent
FILES = WORK / "t23"
TUNING = HERE / "results/asymmetric23-lkh-settings.jsonl"
INSTANCES = bench.ASYM + ["stilt1000.20"]  # stilt is the crane of the performance page
SOLVERS = ["solve", "lkh", "linkern", "fast-tsp", "or-tools"]
# The converted solvers also run with a higher price for parting a city; the table takes the better of the two.
STRONG = ["linkern-strong", "fast-tsp-strong"]
BUDGETS, SEEDS = [1, 10, 60], [1, 2, 3]
# The generators' arguments, as in setup.sh, with a seed that no measured instance has.
TUNE_SEED = 21
GENERATORS = {"rtilt": [1, 0, 2, 1000000], "disk": [10, "10.0000", 1000000], "shop": [50, 1000, "1.000"],
              "super": [20, 2], "stilt": [2, 1, 4, 1000000]}
# LKH is at the optimum on the small public instances anyway, so three types do for their size.
TUNE_ON = {200: ["rtilt", "disk", "stilt"], 1000: list(GENERATORS)}


def convert(costs, largest=65535, strong=False):
    """The symmetric matrix of 2n cities: i is where a tour arrives at city i, n + i where it leaves."""
    n = len(costs)
    off = np.where(np.eye(n, dtype=bool), 0, costs)
    top = int(off.max())
    scaled = min(top, largest // 6 if strong else (largest - 1) // 3)
    arcs = 2 * scaled + np.rint(off * (scaled / top)).astype(np.int64)
    # A tour that parts a city from itself has at least one such pair more, so it is always longer than need be. A higher
    # price gives fewer such tours from a short search, and longer tours from a long one.
    out = np.full((2 * n, 2 * n), 6 * scaled if strong else 3 * scaled + 1, dtype=np.int64)
    out[n:, :n] = arcs
    out[:n, n:] = arcs.T
    out[np.arange(n), np.arange(n) + n] = out[np.arange(n) + n, np.arange(n)] = 0
    np.fill_diagonal(out, 0)
    return out


def back(tour):
    """The tour of the asymmetric instance in a tour of the converted matrix."""
    n = len(tour) // 2
    start = tour.index(0)
    tour = tour[start:] + tour[:start]
    if tour[1] != n:
        tour = tour[:1] + tour[:0:-1]
    arrive, leave = tour[0::2], tour[1::2]
    if any(a >= n or b != a + n for a, b in zip(arrive, leave)):
        raise ValueError("the tour parts a city from itself")
    return arrive


def table(cost, names, budgets, reference, broken=()):
    solvers = list(dict.fromkeys(key[0] for key in cost))
    lines = ["| Instance | Best known | Time | " + " | ".join(solvers) + " |", "|---|---|---|" + "---|" * len(solvers)]
    for name in names:
        best = min([c for key, c in cost.items() if key[1] == name and c is not None] + [reference.get(name, float("inf"))])
        for seconds in budgets:
            row = []
            for solver in solvers:
                found = [c for key, c in cost.items() if key[:3] == (solver, name, seconds)]
                if any(key[:3] == (solver, name, seconds) for key in broken):
                    row.append("failed")
                elif not found or None in found:
                    row.append("no tour")
                else:
                    row.append(f"{statistics.median(100 * (c / best - 1) for c in found):.3f}")
            lines.append(f"| {name} | {best} | {seconds:g} s | " + " | ".join(row) + " |")
    return "\n".join(lines)


def broke(record):
    """Whether a program failed. Records from before the child caught it have an error for a parted city."""
    return "error" in record and "parts a city" not in record["error"]


def better(cost):
    """One result per solver and cell from the two conversions, and the cells where the stronger penalty won."""
    def median(found):
        return float("inf") if not found or None in found else statistics.median(found)

    cells = {}
    for (solver, name, seconds, seed), c in cost.items():
        cells.setdefault((solver, name, seconds), {})[seed] = c
    out, strong = {}, []
    for (solver, name, seconds), found in cells.items():
        if solver.endswith("-strong"):
            continue
        other = cells.get((f"{solver}-strong", name, seconds), {})
        if median(list(other.values())) < median(list(found.values())):
            found = other
            strong.append((solver, name, seconds))
        out |= {(solver, name, seconds, seed): c for seed, c in found.items()}
    return out, strong


def write(path, text):
    part = path.with_name(path.name + ".part")
    part.write_text(text)
    part.replace(path)  # a stop must not leave half a file for later runs


def files(name, costs, strong=False):
    """The instance as LKH reads it and, converted, as linkern does."""
    FILES.mkdir(exist_ok=True)
    native, doubled = FILES / f"{name}.atsp", FILES / f"{name}-2n{'-strong' if strong else ''}.tsp"
    head = lambda kind, n, form: (f"NAME: x\nTYPE: {kind}\nDIMENSION: {n}\nEDGE_WEIGHT_TYPE: EXPLICIT\n"
                                  f"EDGE_WEIGHT_FORMAT: {form}\nEDGE_WEIGHT_SECTION\n")
    if not native.exists():
        rows = "\n".join(" ".join(map(str, row)) for row in costs.tolist())
        write(native, head("ATSP", len(costs), "FULL_MATRIX") + rows + "\nEOF\n")
    if not doubled.exists():
        # linkern adds up a whole tour in 32 bits.
        symmetric = convert(costs, (2**31 - 1) // len(costs), strong)
        rows = "\n".join(" ".join(map(str, row[: i + 1])) for i, row in enumerate(symmetric.tolist()))
        write(doubled, head("TSP", len(symmetric), "LOWER_DIAG_ROW") + rows + "\nEOF\n")
    return native, doubled


def child(solver, file, seconds, seed, out):
    """fast-tsp and OR-Tools, in a process of their own. Building the matrix is not timed, in their favour."""
    bench.INST = file.parent
    if solver == "or-tools":
        bench.child("ortools", file.stem, seconds, seed, out)
        result = json.loads(Path(out).read_text())
        Path(out).unlink()
        if result["wall"] <= late(seconds):
            Path(out).write_text(" ".join(map(str, result["tour"])))
        return
    import fast_tsp
    matrix = convert(bench.load(file.stem)[0], strong=solver.endswith("strong")).astype(np.uint16)
    began = time.perf_counter()
    tour = fast_tsp.find_tour(matrix, duration_seconds=seconds, max_threads=4, seed=seed)
    wall = time.perf_counter() - began
    try:
        tour = back(tour)
    except ValueError:  # a city parted from itself: no tour, and nothing broke down
        return
    if wall <= late(seconds):
        Path(out).write_text(" ".join(map(str, tour)))


def measure(solver, file, seconds, seed, lkh_settings=()):
    """{"cost": of the best tour, "wall": seconds until all had ended}. The cost is None if there is no tour in time,
    and then "error" says so if a program failed instead."""
    bench.INST = file.parent
    data = bench.load(file.stem)
    native, doubled = files(file.stem, data[0], solver.endswith("strong"))
    with tempfile.TemporaryDirectory(dir=FILES) as folder:
        folder = Path(folder)
        out = folder / "tour"
        outs, timeout = [out], late(seconds)
        if solver == "solve":
            commands = [("0-3", [LIB_RUN, file, "tour", seconds, seed, out, 4])]
        elif solver == "lkh":
            out, command = paths.lkh_parameters(folder, native, seconds, seed, list(lkh_settings))
            outs, commands = [out], [("0-3", command)]
        elif solver.startswith("linkern"):  # one core each, the best tour counts
            outs = [folder / f"{copy}.tour" for copy in range(4)]
            commands = [(str(copy), [LINKERN, "-Q", "-s", 10 * seed + copy, "-t", round(0.9 * seconds, 3), "-R", 2_000_000_000, "-o", out, doubled])
                        for copy, out in enumerate(outs)]
        else:
            core = "0-3" if solver.startswith("fast-tsp") else str(bench.CORE)
            commands = [(core, [sys.executable, Path(__file__).resolve(), "child", solver, file, seconds, seed, out])]
            timeout = 2 * seconds + 60  # imports and the matrix are not timed, the call is, in the child
        began = time.monotonic()
        failures = paths.at_once(commands, folder, timeout)
        wall = round(time.monotonic() - began, 2)
        costs = []
        for out in outs:
            try:
                order = order_in(solver.removesuffix("-strong"), out)
                costs.append(bench.score(*data, back(order) if solver.startswith("linkern") else order))
            except (OSError, ValueError, IndexError):  # no tour, a half written one, or a city parted from itself
                pass
        error = {"error": failures[0]} if failures and not costs else {}
        return {"cost": min(costs, default=None), "wall": wall, **error}


def generated(kind, n):
    file = FILES / f"{kind}{n}.{TUNE_SEED}.mat"
    if not file.exists():
        command = [WORK / "atsp/atspgens" / f"{kind}gen", n, TUNE_SEED, *GENERATORS[kind]]
        write(file, subprocess.run(list(map(str, command)), capture_output=True, text=True).stdout)  # exit codes are random
    return file


def size_of(cities):
    """Which generated instances stand for one of this size."""
    return 200 if cities <= 500 else 1000


def tune(sizes, budgets):
    """{(cities, seconds): name in LKH_MATRIX}, chosen on instances that are not measured."""
    finished = {(r["setting"], r["n"], r["seconds"], r["kind"]) for r in paths.read(TUNING) if "error" not in r}
    for n in sizes:
        for seconds in budgets:
            for kind in TUNE_ON[n]:
                for setting, extra in LKH_MATRIX.items():
                    if (setting, n, seconds, kind) not in finished:
                        one = dict(setting=setting, n=n, seconds=seconds, kind=kind)
                        one |= measure("lkh", generated(kind, n), seconds, 1, extra)
                        with open(TUNING, "a") as results:
                            print(json.dumps(one), file=results, flush=True)
    runs = {(r["setting"], r["n"], r["seconds"], r["kind"]): r for r in paths.read(TUNING)}  # a repeat replaces a failure
    chosen = paths.best_settings([r for r in runs.values() if r["n"] in sizes and r["seconds"] in budgets])
    print("LKH for matrices:", chosen)
    return chosen


def main():
    global TUNING
    file, *smoke = sys.argv[1:]
    # A missing tool must stop here, not fill a night with failures.
    missing = [str(path) for path in (LIB_RUN, LINKERN, LKH) if not path.exists()]
    missing += [module for module in ("fast_tsp", "ortools") if not find_spec(module)]
    if missing:
        sys.exit(f"missing: {', '.join(missing)}")
    held = [open(lock, "a") for lock in LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)
    FILES.mkdir(exist_ok=True)
    names, budgets, seeds = INSTANCES, BUDGETS, SEEDS
    if smoke:
        names, budgets, seeds = ["ftv170", "disk1000.20"], [1], [1]
        TUNING = TUNING.with_stem(TUNING.stem + "-smoke")
    instances = WORK / "inst"
    bench.INST = instances
    sizes = {name: size_of(len(bench.load(name)[0])) for name in names}
    chosen = tune(sorted(set(sizes.values())), budgets)
    done = {(r["solver"], r["name"], r["seconds"], r["seed"]): r for r in paths.read(file)}
    turn = 0
    for seed in seeds:
        for seconds in budgets:
            for name in names:
                turn += 1  # another solver begins each time, so that slow drifts hit all of them
                every = SOLVERS + STRONG
                for solver in every[turn % len(every):] + every[:turn % len(every)]:
                    key = solver, name, seconds, seed
                    # OR-Tools takes no seed: once is enough.
                    if key in done and not broke(done[key]) or solver == "or-tools" and seed > 1:
                        continue
                    settings = LKH_MATRIX[chosen[sizes[name], seconds]]
                    done[key] = one = dict(solver=solver, name=name, seconds=seconds, seed=seed,
                                           **measure(solver, instances / f"{name}.mat", seconds, seed, settings))
                    print(*key, one["cost"], f"{one['wall']} s", one.get("error", ""), file=sys.stderr, flush=True)
                    with open(file, "a") as results:
                        print(json.dumps(one), file=results, flush=True)
    every = SOLVERS + STRONG
    cost, strong = better({key: done[key]["cost"] for key in sorted(done, key=lambda k: every.index(k[0]))})
    print(table(cost, names, budgets, bench.REF, [key for key, r in done.items() if broke(r)]))
    print("\nIn time: 1.1 times the limit plus 1 s. failed: the program broke down.")
    print("no tour: none in time, or a converted solver's tour parted a city from itself with both conversions.")
    print("linkern reads the converted matrix as text, and that counts as its time.")
    print("\nCells from the conversion with the higher price:", ", ".join(f"{s} {n} {t} s" for s, n, t in strong))
    print("\nLKH settings:", {f"{n} cities, {seconds} s": setting for (n, seconds), setting in chosen.items()})
    over = {s: max(round(r["wall"] - r["seconds"], 2) for r in done.values() if r["solver"] == s) for s in SOLVERS + STRONG}
    print("Longest wall time over the budget:", over)


if __name__ == "__main__":
    if sys.argv[1] == "child":
        solver, file, seconds, seed, out = sys.argv[2:]
        child(solver, Path(file), int(seconds), int(seed), out)
    else:
        main()
