"""Try variants on the tuning instances: tune.py [-j CORES] BUDGET INST,INST SEEDS 'flags' 'flags' ...
Prints % above the reference (LKH-large, 60 s; best tour seen later may be lower). 1 job per core."""
import re, resource, subprocess, sys, statistics as st
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import Queue
H = Path(__file__).resolve().parent
T = H.parent / "bench/work/tune"
REF = {"E3000.11": 39665581, "E10000.11": 71967643, "E100000.11": 226618979,
       "C3000.11": 18738862, "C10000.11": 33306904, "C100000.11": 106614037,
       "V10000.11": 19710, "V10000.12": 19539, "V80000.11": 159307,
       "C3000.12": 19331650, "C10000.12": 34322203, "E10000.12": 71937562}
def main():
    resource.setrlimit(resource.RLIMIT_AS, (1_500_000_000,) * 2)  # inherited by every run
    a = sys.argv[1:]
    cores = 3
    if a[0] == "-j": cores, a = int(a[1]), a[2:]
    budget, insts, seeds, flags = a[0], a[1].split(","), int(a[2]), a[3:]
    q = Queue()
    for c in (2, 1, 3)[:cores]: q.put(c)
    def job(j):
        f, i, s = j
        c = q.get()
        try:
            r = subprocess.run(["taskset", "-c", str(c), H / "target/release/proto", T / f"{i}.tsp", "--budget", budget, "--seed", str(s), *f.split()], capture_output=True, text=True, timeout=2 * float(budget) + 30)
            g = dict(re.findall(r"(\w+)[=:] ?([\d.e+-]+)", r.stderr))
            assert r.returncode == 0, r.stderr
            return g
        finally: q.put(c)
    with ThreadPoolExecutor(cores) as ex:
        res = {}
        for j, r in zip(js := [(f, i, s) for s in range(1, seeds + 1) for i in insts for f in flags], ex.map(job, js)):
            res.setdefault(j[:2], []).append(r)
    print(f"{"budget " + budget:60}" + "".join(f"{i:>19}" for i in insts), " (excess %, kicks/s in thousands)")
    for f in flags:
        row, tot = "", []
        for i in insts:
            rs = res[f, i]
            x = st.median(100 * (float(r["cost"]) / REF[i] - 1) for r in rs)
            ks = st.median(int(r["kicks"]) / max(1e-9, float(r["wall"]) - float(r["descent_s"])) / 1000 for r in rs)
            tot.append(x); row += f"{x:9.3f} {ks:8.0f}k"
        print(f"{f.replace("--cand 8 --quad 2 --breadth 8,8,3 --kick walk --steps 15","BASE"):60}{row}  mean {st.mean(tot):.3f}", flush=True)
main()
