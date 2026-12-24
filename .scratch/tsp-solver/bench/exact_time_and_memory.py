"""Time, peak memory and result of solve_exact() on symmetric round trips, on one core.

    python exact_time_and_memory.py [--budget SECONDS] FILE ...

FILE is a .tsp file with coordinates or a symmetric .mat file, as setup.sh writes them to work/exact/. With
--budget 0 there is no time limit. Each instance runs in its own process. Every result is compared with exact.tsv, if
the file is listed there: a proof must give the optimum, and no lower bound may be above the reference.

Time covers the call only, including the heuristic start. The peak is that of the process during the call, including
the solver's copy of a matrix, but not NumPy's. Needs the package and NumPy. Nothing else may run at the same time.
Linux only.
"""
import argparse, csv, os, subprocess, sys, time
from pathlib import Path

ap = argparse.ArgumentParser()
ap.add_argument("--budget", type=float, default=10)
ap.add_argument("--child", action="store_true")
ap.add_argument("files", nargs="+", type=Path)
args = ap.parse_args()
if not args.child:
    failed = False
    for file in args.files:
        child = [sys.executable, __file__, "--child", "--budget", str(args.budget), str(file)]
        failed |= subprocess.run(["taskset", "-c", os.environ.get("CORE", "2"), *child]).returncode != 0
    sys.exit(failed)

import numpy as np
import dashing_salesman as ds

file = args.files[0]
text = file.read_text()
if file.suffix == ".mat":
    numbers = text.split()
    n = int(numbers[0])
    instance = ds.Instance.from_matrix(np.array(numbers[2 : 2 + n * n], float).reshape(n, n))
else:
    head, rows = text.split("NODE_COORD_SECTION")
    metric = {"EUC_2D": "rounded", "CEIL_2D": "rounded_up"}[head.split("EDGE_WEIGHT_TYPE")[1].split()[1]]
    xy = [line.split()[1:3] for line in rows.splitlines() if line[:1].isdigit() or line[:1] == " "]
    n = len(xy)
    instance = ds.Instance.from_coordinates(np.array(xy, float), metric=metric)


def status(name):
    with open("/proc/self/status") as f:
        return next(int(line.split()[1]) for line in f if line.startswith(name)) // 1000


with open("/proc/self/clear_refs", "w") as f:
    f.write("5")  # starts a new peak
before, began = status("VmRSS"), time.perf_counter()
result = instance.solve_exact(time_budget=args.budget or None)
took = time.perf_counter() - began
print(f"{file.name}: {n} cities, {'proven' if result.proven_optimal else 'OPEN'} after {took:.2f} s, "
      f"cost {result.cost:.0f}, bound {result.lower_bound:.0f}, gap {result.gap_percent:.3f}%, "
      f"peak {status('VmHWM')} MB ({before} MB before the call)", flush=True)
with open(Path(__file__).with_name("exact.tsv")) as f:
    known = {row["file"]: row for row in csv.DictReader(f, delimiter="\t")}
if row := known.get(file.name):
    reference = float(row["reference"])
    wrong = result.lower_bound > reference
    wrong |= row["optimal"] == "yes" and (result.cost < reference or result.proven_optimal and result.cost != reference)
    if wrong:
        sys.exit(f"WRONG: the reference is {reference:.0f} (optimal: {row['optimal']})")
