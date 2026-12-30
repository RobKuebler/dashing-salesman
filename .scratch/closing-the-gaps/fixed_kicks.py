"""PROTOTYPE for ticket 17: what crossing the threads' tours gains for the same number of kicks. Needs no quiet machine.

usage: fixed_kicks.py LIB_RUN KICKS SEEDS WAYS FILE.tsp ...   (LIB_RUN is lib-run, built from the branch cross-kicked-tours)

KICKS is per thread. 20 are about a millisecond. The clock plays no part, so load does not change the results.
"""
import os
import re
import statistics
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

program, kicks, seeds, ways, *files = sys.argv[1:]
ways = ways.split(",")
print(f"{kicks} kicks on each of 4 threads, mean percent against {ways[0]} ± standard error (shorter in)\n")
print("| Instance |", " | ".join(ways), "|\n|---|" + "---|" * len(ways))


def row(file):
    cost = {}
    for seed in range(1, int(seeds) + 1):
        for way in ways:
            done = subprocess.run([program, file, "tour", "1", str(seed), "/dev/null", "4"], env=os.environ | {"DS_KICKS": kicks, "DS_WAY": way}, capture_output=True, text=True, check=True)
            cost[way, seed] = float(re.search(r"cost=([\d.]+)", done.stderr)[1])
    cells = [f"{statistics.mean(cost[ways[0], s] for s in range(1, int(seeds) + 1)):.0f}"]
    for way in ways[1:]:
        d = [100 * (cost[way, s] / cost[ways[0], s] - 1) for s in range(1, int(seeds) + 1)]
        cells.append(f"{statistics.mean(d):+.3f} ± {statistics.stdev(d) / len(d) ** .5:.3f} ({sum(x < 0 for x in d)}/{len(d)})")
    return f"| {Path(file).stem} | " + " | ".join(cells) + " |"


with ThreadPoolExecutor(2) as pool:  # two at once: only the number of kicks counts, not the time
    for line in pool.map(row, files):
        print(line, flush=True)
