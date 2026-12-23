"""Ticket 16: heuristic start, then exact solve, on one pinned core. Run it under the shared lock.

    python3 run16.py OUT.jsonl SETUP TIME INSTANCE...      SETUP: options of proto-exact, e.g. "--rule 1"
"""
import json, os, re, subprocess, sys, time
from pathlib import Path

HERE = Path(__file__).resolve().parent
WORK = HERE.parent / "bench/work"
EXE = os.environ.get("EXE", HERE / "target/release/proto-exact")
HEUR = WORK / "t14/proto-baseline"
AUTO = os.environ.get("AUTO")  # ticket 20: binary of ticket 14's search for matrices, instead of HEUR
MODE = os.environ.get("MODE", "auto")
PIN = ["taskset", "-c", "2", "prlimit", "--as=1500000000"]


def start(path, budget):
    """Tour of the heuristic solve, cached by budget; its time is kept and counted."""
    new = AUTO and path.suffix == ".mat"
    f = WORK / (f"t20/starts/{path.name}.{budget}.{MODE}" if new else f"t16/starts/{path.name}.{budget}")
    if not f.exists():
        f.parent.mkdir(exist_ok=True)
        cmd = [*PIN, HEUR, path, "--budget", budget, "--seed", 1, "--out", f, "--cand", 8, "--quad", 2, "--breadth"]
        cmd += ["8,8,3", "--kick", "walk", "--steps", 10, "--temp", 1, "--aim", 8, "--ascent", 100, "--step", 1, "--decay", 0.01, "--hop", 0.6, "--repair", 0] if path.suffix == ".tsp" else ["8,8", "--kick", "walk", "--steps", 15, "--temp", 0.3]
        if new: cmd = [*PIN, AUTO, path, "--budget", budget, "--seed", 1, "--out", f, "--cand", 8, "--mode", MODE]
        t0 = time.perf_counter()
        r = subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=20)
        if not f.exists():
            return None, 0, r.stderr[-200:]
        Path(f"{f}.wall").write_text(str(time.perf_counter() - t0))
    return f, float(Path(f"{f}.wall").read_text()), ""


def run(path, setup, limit, budget):
    rec = dict(instance=path.stem if path.suffix in (".tsp", ".mat") else path.name, setup=setup, limit=limit)
    cmd = [*PIN, EXE, path, "--time", limit, *setup.split()]
    if budget == "auto":  # a tenth of a second, more from 50 cities on
        n = int(re.search(r"DIMENSION\s*:\s*(\d+)", path.read_text())[1] if path.suffix == ".tsp" else path.read_text().split(None, 1)[0])
        budget = max(0.1, round(n / 500, 1)) / float(os.environ.get("SHORT", 1))
    if budget:
        f, rec["heur_s"], err = start(path, budget)
        if f: cmd += ["--start", f]
        else: rec["heur_error"] = err
    r = subprocess.run(list(map(str, cmd)), capture_output=True, text=True, timeout=limit * 2 + 20)
    v = dict(re.findall(r"(\w+)=(\S+)", r.stdout))
    if not v:
        return rec | dict(error=(r.stdout + r.stderr)[-300:])
    for k in ("start", "cost", "bound", "gap", "root", "root_s", "s"): rec[k] = float(v[k])
    for k in ("n", "nodes", "trees", "links"): rec[k] = int(v[k])
    return rec | dict(proven=v["proven"] == "true")


if __name__ == "__main__":
    out, setup, limit, paths = Path(sys.argv[1]), sys.argv[2], float(sys.argv[3]), sys.argv[4:]
    with out.open("a") as f:
        for p in paths:
            rec = run(Path(p), setup, limit, os.environ["HEUR"] if os.environ.get("HEUR") == "auto" else float(os.environ.get("HEUR", 0.1)))
            f.write(json.dumps(rec) + "\n")
            f.flush()
