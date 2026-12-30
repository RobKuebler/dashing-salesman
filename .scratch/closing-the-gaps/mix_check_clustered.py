"""Ticket 15: more of the clustered instances with 10,000 cities, where the mix was sometimes longer than main. About 12 minutes.

usage: PYTHON mix_check_clustered.py RESULTS.jsonl PYTHON_MAIN PYTHON_NEW   (a results file of its own)
"""
import statistics
import sys

import mix_check

CASES = [(kind, threads, step) for kind in ("clustered", "clustered path") for threads in (4, 2) for step in ((0.4, 1, 2.5) if (kind, threads) == ("clustered", 2) else (0.4, 1))]
mix_check.runs = lambda: ((kind, 10000, step, step * 10, threads, seed) for seed in (3, 4, 5, 6) for kind, threads, step in CASES)
mix_check.report = lambda file: None
file = sys.argv[1]
mix_check.run(*sys.argv[1:])
cost = {tuple(r["key"]): r["cost"] for r in mix_check.read(file) if "cost" in r}
for kind, threads, step in CASES:
    change = [100 * (cost["new", kind, 10000, step, threads, seed] / cost["main", kind, 10000, step, threads, seed] - 1) for seed in (3, 4, 5, 6)]
    print(f"{kind}, {threads} threads, {step:g} ms per city: mean {statistics.mean(change):+.3f},", " ".join(f"{c:+.3f}" for c in change))
