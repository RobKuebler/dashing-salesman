"""Ticket 09: the same symmetric matrix solved directly and as a converted instance: conversion.py BIN SEEDS
Same cities in the same (Hilbert) order, same candidates per city, equal search time (--fair 1). Three jobs at once."""
import re, subprocess, sys, statistics as st
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from queue import Queue
import numpy as np
W = Path(__file__).resolve().parent.parent / "bench/work"
T = W / "t09"
BIN, SEEDS = sys.argv[1], int(sys.argv[2])
INSTS = "E1000.11 E1000.12 E3000.11 E3000.12 C3000.11 C3000.12".split()
def hilbert(p, bits=16):
    x, y = ((p - p.min(0)) / (p - p.min(0)).max() * (2**bits - 1)).astype(np.int64).T
    d = np.zeros(len(p), np.int64)
    s = 1 << (bits - 1)
    while s:
        rx, ry = (x & s) > 0, (y & s) > 0
        d += s * s * ((3 * rx) ^ ry)
        flip = ~ry & rx
        x, y = np.where(flip, s - 1 - (x & (s - 1)), x & (s - 1)), np.where(flip, s - 1 - (y & (s - 1)), y & (s - 1))
        x, y = np.where(~ry, y, x), np.where(~ry, x, y)
        s >>= 1
    return np.argsort(d)
for i in INSTS:
    if (T / f"{i}.mat").exists(): continue
    p = np.array([l.split()[1:] for l in (W / f"tune/{i}.tsp").read_text().splitlines() if l[:1].isdigit()], float)
    p = p[hilbert(p)]
    m = np.floor(np.hypot(*(p[:, None] - p[None]).transpose(2, 0, 1)) + .5).astype(np.int64)
    (T / f"{i}.mat").write_text(f"{len(p)} S\n" + "\n".join(" ".join(map(str, r)) for r in m))
VARIANTS = [(f"direct {b} s", "tune/{}.tsp", f"--type mat64 --budget {b}") for b in (0.03, 0.1, 0.3, 1, 3)] + [(f"converted {b} s", "t09/{}.mat", f"--budget {b}") for b in (1, 3, 10)]
q = Queue()
for c in (2, 1, 3): q.put(c)
def job(j):
    i, s, (_, f, flags) = j
    c = q.get()
    try:
        r = subprocess.run(["taskset", "-c", str(c), BIN, W / f.format(i), *f"--fair 1 --cand 8 --breadth 8,8 --kick walk --steps 15 --temp 0.3 --seed {s} {flags}".split()], capture_output=True, text=True)
        assert r.returncode == 0, r.stderr[-500:]
        g = lambda k: float(re.search(rf"\b{k}[=:] ?([\d.e+-]+)", r.stderr)[1])
        return g("cost"), g("kicks") / g("search_s")
    finally: q.put(c)
js = [(i, s, v) for i in INSTS for s in range(1, SEEDS + 1) for v in VARIANTS]
with ThreadPoolExecutor(3) as ex: res = dict(zip([(i, s, v[0]) for i, s, v in js], ex.map(job, js)))
print(f"{'% above best seen, kicks/s in thousands':42}" + "".join(f"{i:>17}" for i in INSTS))
for v in VARIANTS:
    print(f"{v[0]:42}" + "".join(f"{st.median(100 * (res[i, s, v[0]][0] / min(r[0] for k, r in res.items() if k[0] == i) - 1) for s in range(1, SEEDS + 1)):9.2f} {st.median(res[i, s, v[0]][1] for s in range(1, SEEDS + 1)) / 1000:6.1f}k" for i in INSTS))
