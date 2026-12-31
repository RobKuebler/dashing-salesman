"""Ticket 19: the strongest way to run LKH on four cores, and then all public instances and times against it.

usage: PYTHON lkh_cores.py RESULTS.jsonl   (about 3 hours, goes on after a stop)

PYTHON needs numpy. It takes the locks in crossing.LOCKS itself, so do not hold them around it. lib-run has to be built.
A setup is VERSION-WAY-PRICES: "copies" are four independent LKH with one thread, "merged" are the same followed by a run
that merges their tours (MERGE_TOUR_FILE), "threads" is one LKH with THREADS = 4. "noprices" is without the subgradient
ascent, with Delaunay candidates, as in ticket 17. All get the same time limit and deadline; wall is what a run really took.
All public instances are then run with the strongest setup of the newest LKH.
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
# A tour that is not written after LATE times the limit, plus a second for reading and writing, does not count.
LATE = 1.1


def lkh(version, folder, name, file, seconds, seed, extra):
    """(tour file, command) of one LKH run"""
    out, par = folder / f"{name}.tour", folder / f"{name}.par"
    lines = [f"PROBLEM_FILE = {file}", f"TOUR_FILE = {out}", f"SEED = {seed}", "MAX_TRIALS = 1000000000", f"TOTAL_TIME_LIMIT = {seconds}", "TRACE_LEVEL = 0"]
    par.write_text("\n".join(lines + extra) + "\n")
    return out, [BUILDS / f"LKH-{version}-Threads/LKH", par]


def run_at_once(runs, cores, deadline, folder):
    """Runs the commands at once and returns the exit codes of those that failed; late ones are killed."""
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0"]
    running = [subprocess.Popen([*limit, "taskset", "-c", core, *map(str, run)], cwd=folder, stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
               for core, run in zip(cores, runs)]
    failed = []
    for process in running:
        try:
            if process.wait(max(0, deadline - time.monotonic())):
                failed.append(process.returncode)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()
    return failed


def cost_of(data, kind, out):
    """None without a tour, also for one that a kill cut off"""
    try:
        return bench.score(*data, rivals.order(kind, out))
    except (FileNotFoundError, IndexError, ValueError):
        return None


def measure(setup, name, seconds, seed):
    """cost of the best tour (None without one), wall seconds, the exit codes of failed runs, and for "merged" whether
    the merging run left a tour"""
    file = crossing.WORK / "inst" / f"{name}.tsp"
    bench.INST = file.parent
    data = bench.load(name)
    with tempfile.TemporaryDirectory(dir=crossing.WORK) as folder:
        folder = Path(folder)
        merge = {}
        began = time.monotonic()
        # One deadline for every setup, because LKH's subgradient ascent does not look at the time limit.
        deadline = began + LATE * seconds + 1
        if setup == "solve":
            out = folder / "solve.tour"
            tours = [(out, "solve")]
            failed = run_at_once([[crossing.LIB_RUN, file, "tour", seconds, 10 * seed, out, 4]], ["0-3"], deadline, folder)
        else:
            version, way, prices = setup.split("-")
            extra = [] if prices == "prices" else ["CANDIDATE_SET_TYPE = DELAUNAY PURE", "EXTRA_CANDIDATES = 4", "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA", "SUBGRADIENT = NO"]
            limit = seconds if way == "copies" else round((1 - MERGE_SHARE) * seconds, 3)
            # The merging run reads the prices and candidates of the first copy instead of computing them again.
            price_files = lambda copy: [f"PI_FILE = {folder}/{copy}.pi", f"CANDIDATE_FILE = {folder}/{copy}.cand"] if way == "merged" and prices == "prices" else []
            if way == "threads":
                runs = [lkh(version, folder, "threads", file, limit, 10 * seed, [*extra, "THREADS = 4", "RUNS = 4"])]
                cores = ["0-3"]
            else:
                runs = [lkh(version, folder, copy, file, limit, 10 * seed + copy, [*extra, "RUNS = 1", *price_files(copy)]) for copy in range(4)]
                cores = ["0", "1", "2", "3"]
            tours = [(out, "lkh") for out, _ in runs]
            failed = run_at_once([run for _, run in runs], cores, deadline, folder)
            if way == "merged":
                costs = {out: cost_of(data, "lkh", out) for out, _ in tours}
                found = [out for out in costs if costs[out] is not None]
                merge = {"merge": False}
                if len(found) > 1:
                    lines = [*extra, "RUNS = 1", *price_files(0), f"INITIAL_TOUR_FILE = {min(found, key=costs.get)}", *(f"MERGE_TOUR_FILE = {out}" for out in found)]
                    out, run = lkh(version, folder, "merge", file, round(MERGE_SHARE * seconds, 3), 10 * seed, lines)
                    failed += run_at_once([run], ["0"], deadline, folder)
                    tours.append((out, "lkh"))
                    merge = {"merge": cost_of(data, "lkh", out) is not None}
        wall = round(time.monotonic() - began, 3)
        costs = [cost_of(data, kind, out) for out, kind in tours]
        return dict(cost=min((c for c in costs if c is not None), default=None), wall=wall, failed=failed, **merge)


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
    print("Merged without a tour:", {setup: sum(r.get("merge") is False for r in ran[setup]) for setup in setups if "-merged-" in setup})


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
    again = [next(setup for setup in ranked if setup.startswith("3.0.15-")), "solve"]
    run(again, public)
    print()
    table(results, again, public)


if __name__ == "__main__":
    main()
