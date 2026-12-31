"""PROTOTYPE for ticket 17: compares variants of solve on generated instances, one run at a time on four threads.

usage: PYTHON tune.py RESULTS.jsonl STEPS SEEDS VARIANT ... [-- INSTANCE ...]

STEPS are milliseconds per city, as 0.1,0.3, or with SECONDS_=1 in the environment seconds. A VARIANT is NAME:KEY=VALUE,... with keys DS_... from search.rs without DS_,
or fast-tsp. T=1 sets the number of threads, BIN=clean1 takes work/clean1 instead of LIB_RUN, and MODE=free finds a path as in lib-run. The first variant is the base. Goes on after a stop; prints only the variants named.
"""
import fcntl
import json
import os
import re
import statistics
import subprocess
import sys
from pathlib import Path

import crossing

HERE = Path(__file__).resolve().parent
SET = "E3000.11 C3000.11 G3000.11 R3000.13 E10000.11 C10000.11 G10000.11 R10000.14".split()
file, steps, seeds, *variants = sys.argv[1:]
instances = SET
if "--" in variants:
    at = variants.index("--")
    variants, instances = variants[:at], variants[at + 1 :]
steps, seeds = [float(s) for s in steps.split(",")], range(int(os.environ.get("FIRST_SEED", 1)), int(os.environ.get("FIRST_SEED", 1)) + int(seeds))
LIB_RUN = os.environ.get("LIB_RUN", crossing.LIB_RUN)


def path(name):
    if name in crossing.OPTIMA:
        return crossing.WORK / "inst" / f"{name}.tsp"
    for file in [HERE / "work" / f"{name}.tsp", HERE / "work" / f"{name}.mat", crossing.WORK / "tune" / f"{name}.mat"]:
        if file.exists():
            return file
    return crossing.file_of(name, HERE / "work")


def measure(variant, name, step, seed):
    crossing.bench.INST = path(name).parent
    cities = len(crossing.bench.load(name)[0])
    budget = step if os.environ.get("SECONDS_") else step * cities / 1000
    label, _, settings = variant.partition(":")
    settings = dict(part.split("=") for part in settings.split(",") if part)
    threads = settings.pop("T", "4")
    program, mode = settings.pop("BIN", None), settings.pop("MODE", "tour")
    program = HERE / "work" / program if program else LIB_RUN
    out = HERE / "work/tune.tour"
    out.unlink(missing_ok=True)
    if label.startswith("fast-tsp"):
        command = [sys.executable, HERE / "fast_tsp_cores.py", path(name), str(budget), str(seed), out, threads]
    else:
        command = [program, path(name), mode, str(budget), str(seed), out, threads]
    limit = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "taskset", "-c", "0-3"]
    env = os.environ | {f"DS_{key}": value for key, value in settings.items()}
    done = subprocess.run([*limit, *command], env=env, capture_output=True, text=True)
    if done.returncode or not out.exists():
        sys.exit(f"{variant} {name}: {done.stderr[-500:]}")
    if mode != "tour":
        return float(re.search(r"cost=(\S+)", done.stderr)[1])
    order = [int(city) for city in out.read_text().split()]
    assert len(set(order)) == cities == len(order)
    return crossing.bench.score(*crossing.bench.load(name), order)


held = [open(lock, "a") for lock in crossing.LOCKS]
for lock in held:
    fcntl.flock(lock, fcntl.LOCK_EX)
key = lambda r: (r["variant"], r["name"], r["step"], r["seed"])
cost = {key(r): r["cost"] for r in map(json.loads, open(file))} if Path(file).exists() else {}
turn = 0
for seed in seeds:
    for step in steps:
        for name in instances:
            turn += 1
            for variant in variants[turn % len(variants) :] + variants[: turn % len(variants)]:
                if (variant, name, step, seed) not in cost:
                    cost[variant, name, step, seed] = found = measure(variant, name, step, seed)
                    with open(file, "a") as results:
                        print(json.dumps(dict(variant=variant, name=name, step=step, seed=seed, cost=found)), file=results)

best = dict(crossing.OPTIMA)
for (_, name, _, _), c in cost.items():
    best[name] = min(c, best.get(name, c))
base = variants[0]
print(f"{base}: percent above the best tour seen. Others: percent against it, mean over {len(seeds)} seeds; all: mean ± standard error over instances\n")
print("| Variant | ms/city |", " | ".join(instances), "| all |\n|---|---|" + "---|" * (len(instances) + 1))
for step in steps:
    for variant in variants:
        means = []
        for name in instances:
            other = lambda s: best[name] if variant == base else cost[base, name, step, s]
            means.append(statistics.mean(100 * (cost[variant, name, step, s] / other(s) - 1) for s in seeds))
        error = statistics.stdev(means) / len(means) ** 0.5 if len(means) > 1 else 0
        sign = "" if variant == base else "+"
        print(f"| {variant} | {step:g} |", " | ".join(f"{m:{sign}.3f}" for m in means), f"| {statistics.mean(means):{sign}.3f} ± {error:.3f} |")
