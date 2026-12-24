"""Ticket 09: time for the identical search path on array and two-level list: structure.py [-j CORES] INST=KICKS,... SEEDS 'BIN flags' ...
The first variant is the base. Prints its seconds and the median speed-up of the others; tours must be equal."""
import re, resource, subprocess, sys, statistics as st
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import Queue
W = Path(__file__).resolve().parent.parent / "bench/work"
resource.setrlimit(resource.RLIMIT_AS, (1_500_000_000,) * 2)
a, cores = sys.argv[1:], 1
if a[0] == "-j": cores, a = int(a[1]), a[2:]
insts, seeds, variants = [x.split("=") for x in a[0].split(",")], int(a[1]), a[2:]
q = Queue()
for c in (2, 1, 3)[:cores]: q.put(c)
def job(j):
    (i, kicks), s, v = j
    c = q.get()
    try:
        exe, *f = v.split()
        p = next(p for d in ("inst", "tune") if (p := W / d / f"{i}.tsp").exists())
        r = subprocess.run(["taskset", "-c", str(c), exe, p, *"--budget 9999 --fixed 1 --cand 8 --quad 2 --breadth 8,8,3 --kick walk --steps 10 --temp 0.1 --aim 8 --step 1 --decay 0.01 --share_ascent 1 --ascent".split(), "10" if int(i[1:].split(".")[0] if i[0] in "ECV" else 0) > 200000 else "50", "--hop", "0.6", "--repair", "0", "--maxkicks", kicks, "--seed", str(s), "--out", "/dev/null", *f], capture_output=True, text=True)
        assert r.returncode == 0, r.stderr[-500:]
        g = lambda k: float(re.search(rf"\b{k}[=:] ?([\d.e+-]+)", r.stderr)[1])
        return g("cost"), g("search_s"), g("descent_s") - g("t_start")
    finally: q.put(c)
js = [(i, s, v) for i in insts for s in range(1, seeds + 1) for v in variants]
with ThreadPoolExecutor(cores) as ex: res = dict(zip([(j[0][0], j[1], j[2]) for j in js], ex.map(job, js)))
print(f"{'':44}" + "".join(f"{i[0]:>13}" for i in insts))
base = variants[0]
print(f"{base[-43:]:44}" + "".join(f"{st.median(res[i[0], s, base][1] for s in range(1, seeds + 1)):12.2f}s" for i in insts))
for v in variants[1:]:
    row = ""
    for i, _ in insts:
        rs = [(res[i, s, base], res[i, s, v]) for s in range(1, seeds + 1)]
        same = all(x[0] == y[0] for x, y in rs)
        row += f"{st.median(x[1] / y[1] for x, y in rs):12.2f}{'x' if same else '!'}"
    print(f"{v[-43:]:44}{row}")
print(f"{'first descent, last variant':44}" + "".join(f"{st.median(res[i[0], s, base][2] / res[i[0], s, variants[-1]][2] for s in range(1, seeds + 1)):12.2f}x" for i in insts))
