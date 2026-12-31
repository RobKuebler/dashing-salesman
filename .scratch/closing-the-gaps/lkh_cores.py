"""Ticket 19: the strongest way to run LKH on four cores, and then all public instances and times against it.

usage: PYTHON lkh_cores.py RESULTS.jsonl   (about 3 hours, goes on after a stop)

PYTHON needs numpy. It takes the locks in crossing.LOCKS itself, so do not hold them around it. lib-run has to be built.
A setup is VERSION-WAY-PRICES: "copies" are four independent LKH with one thread, "merged" are the same followed by a run
that merges their tours (MERGE_TOUR_FILE), "threads" is one LKH with THREADS = 4. "noprices" is without the subgradient
ascent, with Delaunay candidates, as in ticket 17. All four cores get the same time limit; wall is what a run really took.
"""
import fcntl
import json
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import crossing
import rivals
from crossing import bench

HERE = Path(__file__).resolve().parent
BUILDS = crossing.WORK / "lkh-threads"
SETUPS = [f"{version}-{way}-{prices}" for version in ("2.0.12", "3.0.15") for way in ("copies", "merged", "threads") for prices in ("prices", "noprices")]
PILOT = [("pcb3038", 1), ("pcb3038", 10), ("fnl4461", 10), ("E10k.0", 10), ("E10k.0", 60), ("C10k.0", 10), ("E100k.0", 60)]
SEEDS = (1, 2, 3)
# The part of the time that "merged" and "threads" leave for merging the tours at the end.
MERGE_SHARE = 0.1


def lkh(version, folder, name, file, seconds, seed, extra):
    """(tour file, command) of one LKH run"""
    out, par = folder / f"{name}.tour", folder / f"{name}.par"
    lines = [f"PROBLEM_FILE = {file}", f"TOUR_FILE = {out}", f"SEED = {seed}", "MAX_TRIALS = 1000000000", f"TOTAL_TIME_LIMIT = {seconds}", "TRACE_LEVEL = 0"]
    par.write_text("\n".join(lines + extra) + "\n")
    return out, [BUILDS / f"LKH-{version}-Threads/LKH", par]


def together(runs, cores, seconds, folder, memory="3G"):
    """Runs the commands at once and returns the exit codes of those that failed; late ones are killed."""
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={memory}", "-p", "MemorySwapMax=0"]
    running = [subprocess.Popen([*limit, "taskset", "-c", core, *map(str, run)], cwd=folder, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
               for core, run in zip(cores, runs)]
    deadline, failed = time.monotonic() + 2 * seconds + 5, []
    for process in running:
        try:
            if process.wait(max(0, deadline - time.monotonic())):
                failed.append(process.returncode)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    return failed


def measure(setup, name, seconds, seed):
    """cost of the best tour (None without one), wall seconds, and the exit codes of failed runs"""
    file = crossing.WORK / "inst" / f"{name}.tsp"
    bench.INST = file.parent
    with tempfile.TemporaryDirectory(dir=crossing.WORK) as folder:
        folder = Path(folder)
        began = time.monotonic()
        if setup == "solve":
            out = folder / "solve.tour"
            tours = [(out, "solve")]
            failed = together([[crossing.LIB_RUN, file, "tour", seconds, 10 * seed, out, 4]], ["0-3"], seconds, folder)
        else:
            version, way, prices = setup.split("-")
            extra = [] if prices == "prices" else ["CANDIDATE_SET_TYPE = DELAUNAY PURE", "EXTRA_CANDIDATES = 4", "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA", "SUBGRADIENT = NO"]
            limit = seconds if way == "copies" else round((1 - MERGE_SHARE) * seconds, 3)
            if way == "threads":
                runs = [lkh(version, folder, "threads", file, limit, 10 * seed, [*extra, "THREADS = 4", "RUNS = 4"])]
                cores, memory = ["0-3"], "8G"
            else:
                # The merging run reads the prices and candidates of the first copy instead of computing them again.
                saved = lambda copy: [f"PI_FILE = {folder}/{copy}.pi", f"CANDIDATE_FILE = {folder}/{copy}.cand"] if way == "merged" and prices == "prices" else []
                runs = [lkh(version, folder, copy, file, limit, 10 * seed + copy, [*extra, "RUNS = 1", *saved(copy)]) for copy in range(4)]
                cores, memory = "0123", "3G"
            tours = [(out, "lkh") for out, _ in runs]
            failed = together([run for _, run in runs], cores, seconds, folder, memory)
            found = [out for out, _ in tours if out.exists()]
            if way == "merged" and len(found) > 1:
                best = min(found, key=lambda out: bench.score(*bench.load(name), rivals.order("lkh", out)))
                lines = [*extra, "RUNS = 1", *saved(0), f"INITIAL_TOUR_FILE = {best}", *(f"MERGE_TOUR_FILE = {out}" for out in found)]
                short = round(MERGE_SHARE * seconds, 3)
                out, run = lkh(version, folder, "merge", file, short, 10 * seed, lines)
                failed += together([run], ["0"], short, folder)
                tours.append((out, "lkh"))
        wall = round(time.monotonic() - began, 3)
        data = bench.load(name)
        costs = [bench.score(*data, rivals.order(kind, out)) for out, kind in tours if out.exists()]
        return dict(cost=min(costs, default=None), wall=wall, failed=failed)


def excess(cost, name):
    return 100 * (cost / rivals.BEST[name] - 1)


def strongest(cost):
    """The setups, strongest first: fewest runs without a tour, then shortest mean over the cells of the median excess.
    cost: {(setup, instance, seconds, seed): cost or None}"""
    cells = {}
    for (setup, name, seconds, _), c in cost.items():
        cells.setdefault(setup, {}).setdefault((name, seconds), []).append(c)

    def rank(setup):
        missing = sum(c is None for costs in cells[setup].values() for c in costs)
        medians = [statistics.median(excess(c, name) for c in costs if c is not None) for (name, _), costs in cells[setup].items() if any(costs)]
        return missing, statistics.mean(medians) if medians else float("inf")

    return sorted(cells, key=rank)


def table(results, setups, cells):
    print("| Instance | Seconds |", " | ".join(setups), "|\n|---|---|" + "---|" * len(setups))
    for name, seconds in cells:
        row = []
        for setup in setups:
            costs = [results[setup, name, seconds, seed]["cost"] for seed in SEEDS]
            row.append("no tour" if None in costs else f"{statistics.median(excess(c, name) for c in costs):.3f}")
        print(f"| {name} | {seconds:g} |", " | ".join(row), "|")
    ran = {setup: [results[setup, name, seconds, seed] for name, seconds in cells for seed in SEEDS] for setup in setups}
    print("\nLargest wall time / limit:", {setup: round(max(r["wall"] / r["seconds"] for r in ran[setup]), 2) for setup in setups})
    print("Failed runs:", {setup: sum(bool(r["failed"]) for r in ran[setup]) for setup in setups})


def main():
    file = Path(sys.argv[1])
    needed = [crossing.LIB_RUN, *(BUILDS / f"LKH-{v}-Threads/LKH" for v in ("2.0.12", "3.0.15"))]
    assert all(p.exists() for p in needed), f"not built: {[str(p) for p in needed if not p.exists()]}"
    held = [open(lock, "a") for lock in crossing.LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)
    results = {(r["setup"], r["name"], r["seconds"], r["seed"]): r for r in map(json.loads, file.open())} if file.exists() else {}

    def run(setups, cells):
        for seed in SEEDS:
            for turn, (name, seconds) in enumerate(cells):
                for setup in setups[turn % len(setups):] + setups[: turn % len(setups)]:  # another one begins each time
                    if (setup, name, seconds, seed) not in results:
                        record = dict(setup=setup, name=name, seconds=seconds, seed=seed, **measure(setup, name, seconds, seed))
                        results[setup, name, seconds, seed] = record
                        with file.open("a") as out:
                            print(json.dumps(record), file=out)

    run(SETUPS, PILOT)
    ranked = strongest({key: r["cost"] for key, r in results.items() if key[0] in SETUPS and key[1:3] in PILOT})
    table(results, ranked, PILOT)
    print("\nStrongest first:", ranked)
    public = sorted({(r["name"], r["seconds"]) for r in map(json.loads, (HERE / "results/2026-12-31-rivals.jsonl").open())})
    again = [ranked[0], "solve"]
    run(again, public)
    print()
    table(results, again, public)


if __name__ == "__main__":
    main()
