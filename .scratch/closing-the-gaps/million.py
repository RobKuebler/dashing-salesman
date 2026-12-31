"""Ticket 24: solve against linkern and LKH at 1 million cities, all on four cores, one run at a time. About 5 hours.

usage: PYTHON million.py RESULTS.jsonl | report RESULTS.jsonl   (goes on after a stop)

PYTHON needs numpy. Build lib-run first. Takes the three benchmark locks and waits for them.
"""
import fcntl
import json
import shlex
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
NAMES = ["E1000000.11", "C1000000.11"]
SECONDS = [20, 50, 100, 200, 500]  # 0.02 to 0.5 ms per city
SEEDS = 3
SOLVERS = ["solve", "linkern", "lkh"]
LIMIT = 8  # GB per run, all copies of a solver together

# LKH as ticket 19 finds it strongest goes here. For a threaded build: copies 1 and a "THREADS = 4" line.
LKH = crossing.WORK / "lkh/LKH-2.0.11/LKH"
LKH_COPIES = 4
LKH_LINES = []  # on top of the settings for large instances in rivals.py


def run(commands, deadline, limit, cwd=None):
    """Runs the commands at once in one memory limit, kills what still runs at the deadline."""
    lines = [f"timeout -s KILL {deadline} {shlex.join(map(str, c))} >/dev/null 2>&1 & p{i}=$!" for i, c in enumerate(commands)]
    lines += [f"wait $p{i}; echo exit $?" for i in range(len(commands))]
    lines += ['g=/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)', 'echo peak $(cat $g/memory.peak)', "grep '^oom_kill ' $g/memory.events"]
    scope = ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={limit}", "-p", "MemorySwapMax=0", "-p", "OOMPolicy=continue"]
    began = time.perf_counter()
    done = subprocess.run([*scope, "sh", "-c", "\n".join(lines)], stdin=subprocess.DEVNULL, capture_output=True, text=True, cwd=cwd)
    wall = time.perf_counter() - began
    said = [line.split() for line in done.stdout.splitlines()]
    values = {key: int(value) for key, value in said}
    if "peak" not in values:
        sys.exit(f"the run broke: {done.returncode} {done.stderr}")
    return dict(wall=round(wall, 2), peak_mb=values["peak"] // 1_000_000, oom=values["oom_kill"],
                exits=[int(value) for key, value in said if key == "exit"])


def commands(solver, file, seconds, seed, folder):
    """[(tour file, command)], one per copy"""
    if solver == "solve":
        out = folder / "tour"
        return [(out, ["taskset", "-c", "0-3", crossing.LIB_RUN, file, "tour", seconds, seed, out, 4])]
    copies = 4 if solver == "linkern" else LKH_COPIES
    result = []
    for copy in range(copies):
        out, command = rivals.command("lkh-large" if solver == "lkh" else solver, file, seconds, 10 * seed + copy, folder, 1)
        if solver == "lkh":
            par = command[1]
            par.write_text(par.read_text() + "".join(f"{line}\n" for line in LKH_LINES))
            command = [LKH, par]
        result.append((out, ["taskset", "-c", copy if copies > 1 else "0-3", *command]))
    return result


def measure(solver, name, seconds, seed):
    file = crossing.file_of(name, None)
    bench.INST = file.parent
    (HERE / "work").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=HERE / "work") as folder:
        copies = commands(solver, file, seconds, seed, Path(folder))
        result = run([command for _, command in copies], 2 * seconds + 5, f"{LIMIT}G", folder)
        data = bench.load(name)
        costs = []
        for (out, _), code in zip(copies, result["exits"]):
            if code in (126, 127):  # not found or not runnable: our mistake, not the solver's result
                sys.exit(f"{solver} {name} {seconds} s seed {seed}: exit {code}")
            # A killed copy may have left half a tour. LKH writes none if the time ends before its first trial.
            if code == 0 and out.exists():
                costs.append(bench.score(*data, rivals.order(solver, out)))
    return dict(cost=min(costs, default=None), **result)


def report(records):
    best = {}
    for r in records:
        if r["cost"] is not None:
            best[r["name"]] = min(r["cost"], best.get(r["name"], r["cost"]))
    cells = {}
    for r in records:
        cells.setdefault((r["name"], r["seconds"]), {}).setdefault(r["solver"], []).append(r)
    lines = ["Median percent above the best tour of all runs (largest peak memory, longest wall time)", "",
             f"| Instance | Time | {' | '.join(SOLVERS)} |", "|---|---|" + "---|" * len(SOLVERS)]
    for (name, seconds), found in cells.items():
        row = []
        for solver in SOLVERS:
            runs = found.get(solver)
            if not runs:
                row.append("-")
                continue
            excess = [None if r["cost"] is None else 100 * (r["cost"] / best[name] - 1) for r in runs]
            if None not in excess:
                median = f"{statistics.median(excess):.3f}"
            else:  # why, from the runs without a tour; exit 137 is killed, at the deadline or for memory
                lost = [r for r in runs if r["cost"] is None]
                codes = sorted({code for r in lost for code in r["exits"]} - {0, 137})
                median = "no tour" + (f", over {LIMIT} GB" if any(r["oom"] for r in lost) else "")
                median += f", exit {', '.join(map(str, codes))}" if codes else ""
            row.append(f"{median} ({max(r['peak_mb'] for r in runs)} MB, {max(r['wall'] for r in runs):.0f} s)")
        lines.append(f"| {name} | {seconds:g} s | {' | '.join(row)} |")
    full = [f"{r['solver']} {r['name']} {r['seconds']:g} s seed {r['seed']}" for r in records if r["oom"]]
    lines += ["", f"Did not fit into the {LIMIT} GB limit: {', '.join(full) or 'none'}",
              f"Commits measured: {', '.join(sorted({r['commit'] for r in records}))}"]
    return "\n".join(lines)


def wait_for_ram():
    """The limit only protects the desktop if it fits into what is free."""
    while (free := int(Path("/proc/meminfo").read_text().split("MemAvailable:")[1].split()[0])) < LIMIT * 1024**2:
        print(f"only {free // 1024} MB of RAM available, waiting for {LIMIT} GB", flush=True)
        time.sleep(60)


def main():
    if sys.argv[1] == "report":
        return print(report([json.loads(line) for line in open(sys.argv[2])]))
    file = Path(sys.argv[1])
    held = [open(lock, "a") for lock in crossing.LOCKS]
    for lock in held:
        fcntl.flock(lock, fcntl.LOCK_EX)
    git = lambda *args: subprocess.run(["git", "-C", HERE, *args], check=True, capture_output=True, text=True).stdout.strip()
    if git("status", "--porcelain", "--", "../../dashing-salesman"):
        sys.exit("the library has uncommitted changes")
    commit = git("rev-parse", "--short", "HEAD")
    records = [json.loads(line) for line in file.read_text().splitlines()] if file.exists() else []
    done = {(r["solver"], r["name"], r["seconds"], r["seed"]) for r in records}
    for seed in range(1, SEEDS + 1):  # one seed after the other, so that a stop leaves complete seeds
        for name in NAMES:
            for seconds in SECONDS:
                for solver in SOLVERS:
                    if (solver, name, seconds, seed) in done:
                        continue
                    wait_for_ram()
                    record = dict(solver=solver, name=name, seconds=seconds, seed=seed, commit=commit,
                                  **measure(solver, name, seconds, seed))
                    records.append(record)
                    with open(file, "a") as results:
                        print(json.dumps(record), file=results)
                    print(record, flush=True)
    print(report(records))


if __name__ == "__main__":
    main()
