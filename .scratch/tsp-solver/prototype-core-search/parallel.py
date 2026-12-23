"""Ticket 19: does searching tour segments in parallel beat one core? Same settings and scoring as bench.py.

    ../bench/work/venv/bin/python parallel.py [quick]     (appends to ../bench/work/t19.jsonl, skips finished runs)
"""
import json, os, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "bench"))
from bench import INST, REF, TMP, load, score  # noqa: E402

PROTO, OUT = HERE / "target/release/proto", HERE.parent / "bench/work/t19.jsonl"
INSTANCES = ["E10k.0", "C10k.0", "xmc10150", "pla85900", "E100k.0", "C100k.0"]
PIN = {0: "2", 1: "2", 4: "0-3", 8: "0-7"}  # CPUs 0-3 are the four physical cores, 4-7 their siblings


def run(name, budget, seed, threads, serial):
    data, metric = load(name)
    out = TMP / "t19.tour"
    out.unlink(missing_ok=True)
    # bench.py's rule (more time per city, hotter start), counting time on every physical core
    temp = min(1, max(0.1, 0.1 * budget * 1000 * max(1, min(threads, 4)) / len(data)))
    cmd = ["taskset", "-c", PIN[threads], "prlimit", "--as=1500000000", PROTO, INST / f"{name}.tsp",
           "--budget", budget, "--seed", seed, "--out", out, "--cand", 8, "--quad", 2, "--breadth", "8,8,3",
           "--kick", "walk", "--steps", 10, "--temp", temp, "--aim", 8, "--ascent", 100, "--step", 1,
           "--decay", 0.01, "--hop", 0.6, "--repair", 0, "--threads", threads, "--serial", serial]
    t0 = time.perf_counter()
    p = subprocess.run([str(x) for x in cmd], capture_output=True, text=True, check=True, timeout=2 * budget + 60)
    cost = score(data, metric, [int(x) for x in out.read_text().split()])
    log = p.stderr
    return dict(instance=name, budget=budget, seed=seed, threads=threads, serial=serial, excess_pct=100 * (cost / REF[name] - 1),
                wall=time.perf_counter() - t0, load1=os.getloadavg()[0],
                kicks=int(log.split("kicks: ")[-1].split()[0].strip(",")),
                descent_s=float(log.split("descent_s: ")[-1].split()[0].strip(",")))


done = set()
if OUT.exists():
    done = {tuple(json.loads(x)[k] for k in ("instance", "budget", "seed", "threads", "serial")) for x in OUT.read_text().splitlines()}
# threads 0: today's one-core search. serial: share of each round in which one thread searches the whole tour.
jobs = [(i, b, s, t, x) for s in (1, 2) for b in (10, 60) for i in INSTANCES for t, x in ((0, 0), (4, 0.25), (8, 0.25))]
jobs += [(i, 10, s, 4, 0) for s in (1, 2) for i in INSTANCES]  # without the whole-tour phase
jobs += [(i, 10, 1, 1, 0.25) for i in INSTANCES]  # control: pieces on one core
if "quick" in sys.argv:
    jobs = [("C10k.0", 10, 1, t, x) for t, x in ((0, 0), (4, 0.25))]
for j in jobs:
    if j not in done:
        r = run(*j)
        print(r, flush=True)
        with OUT.open("a") as f:
            f.write(json.dumps(r) + "\n")
