"""Ticket 24: solve against linkern and LKH at 1 million cities, all on four cores, one run at a time. About 6.5 hours.

usage: PYTHON million.py RESULTS.jsonl | report RESULTS.jsonl   (goes on after a stop)

PYTHON is bench/work/venv. Build lib-run first. Takes the three benchmark locks and waits for them.

LKH is ticket 19's setup (four threads and runs, without prices). As in tickets 19 and 22, a run is killed at 1.1 times
the limit plus 1 s, and a solver without a tour by then has none. Nobody is charged for reading the file: each program's
cutoff, and LKH's limit, are longer by its own reading time, measured first (READ_TIMES): parsing only, no tour or
candidates.
"""
import fcntl
import json
import re
import shlex
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import crossing
import paths
import rivals
from crossing import bench

HERE = Path(__file__).resolve().parent
NAMES = ["E1000000.11", "C1000000.11"]
SECONDS = [20, 50, 100, 200, 500]  # 0.02 to 0.5 ms per city
SEEDS = 3
SOLVERS = ["solve", "linkern", "lkh-3.0.15", "lkh-2.0.12"]  # both threaded LKH of ticket 19, which differed little
LIMIT = 5  # GB per run, all copies of a solver together; about 6 GB are free on this machine
READ_TIMES = HERE / "results/2027-01-01-million-read-times.json"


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


def commands(solver, file, seconds, seed, folder, reading):
    """[(tour file, command)], one per process. The rules are those of tickets 19 and 22 (paths.py)."""
    if solver == "solve":
        out = folder / "tour"
        return [(out, ["taskset", "-c", "0-3", crossing.LIB_RUN, file, "tour", seconds, seed, out, 4])]
    if solver == "linkern":
        outs = [folder / f"{copy}.tour" for copy in range(4)]
        # Its -t starts after reading, and leaves the last tenth for writing.
        return [(out, ["taskset", "-c", copy, paths.LINKERN, "-Q", "-s", 10 * seed + copy, "-t", round(0.9 * seconds), "-R", 2_000_000_000, "-o", out, file])
                for copy, out in enumerate(outs)]
    # LKH's limit starts before reading, so reading comes on top.
    out, (_, par) = paths.lkh_parameters(folder, file, seconds, 10 * seed, paths.LKH_COORDINATES, reading)
    version = solver.removeprefix("lkh-")
    return [(out, ["taskset", "-c", "0-3", crossing.WORK / f"lkh-threads/LKH-{version}-Threads/LKH", par])]


def measure(solver, name, seconds, seed, reading):
    file = crossing.file_of(name, None)
    bench.INST = file.parent
    (HERE / "work").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=HERE / "work") as folder:
        copies = commands(solver, file, seconds, seed, Path(folder), reading)
        result = run([command for _, command in copies], round(paths.late(seconds) + reading, 2), f"{LIMIT}G", folder)
        data = bench.load(name)
        costs = []
        for (out, _), code in zip(copies, result["exits"]):
            if code in (126, 127):  # not found or not runnable: our mistake, not the solver's result
                sys.exit(f"{solver} {name} {seconds} s seed {seed}: exit {code}")
            # A killed copy may have left half a tour. LKH writes none if the time ends before its first trial.
            if code == 0 and out.exists():
                costs.append(bench.score(*data, rivals.order("lkh" if solver.startswith("lkh") else solver, out)))
    return dict(cost=min(costs, default=None), read=reading, **result)


# What a program says when it has read the file, before any work on the tour. linkern names the time of the step after it.
SAID = {"linkern": rb"Time to build kdtree: ([\d.]+)\n", "lkh": rb"Reading PROBLEM_FILE: .*? done"}


def until_said(command, pattern, folder, limit=LIMIT):
    """(seconds until the program printed this, the match). The program is killed then."""
    scope = ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={limit}G", "-p", "MemorySwapMax=0", "taskset", "-c", "0-3"]
    began = time.perf_counter()
    with subprocess.Popen([*scope, *map(str, command)], cwd=folder, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT) as process:
        said = b""
        while not (found := re.search(pattern, said)):
            more = process.stdout.read1()
            if not more:
                sys.exit(f"measuring the reading time failed, no {pattern}: {said[-300:]}")
            said += more
        taken = time.perf_counter() - began
        process.kill()
    return taken, found


def time_to_read(solver, file, folder):
    """Seconds a run spends reading the file, and nothing else. lib-run says how long solve took, the rest is reading
    (and starting and writing the tour). linkern and LKH are stopped as soon as they have read it."""
    if solver == "solve":
        began = time.perf_counter()
        done = subprocess.run([*map(str, [crossing.LIB_RUN, file, "tour", 0.001, 1, folder / "read.tour", 4])], check=True, capture_output=True, text=True)
        return round(time.perf_counter() - began - float(re.search(r"wall=([\d.]+)", done.stderr)[1]), 2)
    if solver == "linkern":
        taken, found = until_said([paths.LINKERN, "-o", folder / "read.tour", file], SAID["linkern"], folder)
        return round(taken - float(found[1]), 2)
    par = folder / "read.par"
    par.write_text(f"PROBLEM_FILE = {file}\nTRACE_LEVEL = 1\n")
    command = [crossing.WORK / f"lkh-threads/LKH-{solver.removeprefix('lkh-')}-Threads/LKH", par]
    return round(until_said(command, SAID["lkh"], folder)[0], 2)


def read_times():
    """{solver: the longer reading time of the instances}, measured once and kept in READ_TIMES."""
    times = json.loads(READ_TIMES.read_text()) if READ_TIMES.exists() else {}
    (HERE / "work").mkdir(exist_ok=True)
    for solver in SOLVERS:
        for name in NAMES:
            if name not in times.setdefault(solver, {}):
                wait_for_ram()
                with tempfile.TemporaryDirectory(dir=HERE / "work") as folder:
                    times[solver][name] = time_to_read(solver, crossing.file_of(name, None), Path(folder))
                READ_TIMES.write_text(json.dumps(times, indent=1) + "\n")
                print("reading", solver, name, times[solver][name], flush=True)
    return {solver: max(of.values()) for solver, of in times.items()}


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
    read = {r["solver"]: r["read"] for r in records if "read" in r}
    if read:
        lines += ["", f"Reading time on top of the cutoff (and of LKH's limit), seconds: {', '.join(f'{k} {v:g}' for k, v in read.items())}"]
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
    reading = read_times()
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
                                  **measure(solver, name, seconds, seed, reading[solver]))
                    records.append(record)
                    with open(file, "a") as results:
                        print(json.dumps(record), file=results)
                    print(record, flush=True)
    print(report(records))


if __name__ == "__main__":
    main()
