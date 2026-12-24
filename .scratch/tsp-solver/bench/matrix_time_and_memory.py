"""Time, peak memory and result of lower_bound() or solve() on matrices made from TSPLIB files, on one core.

    python matrix_time_and_memory.py [--cities N] [--solve SECONDS] FILE.tsp ...

Three matrices per file, each in its own process: the rounded distances (symmetric), each direction dearer by its own
random share of up to 30% (asymmetric, as in design ticket 18), and the distances plus a service time per city
(symmetric apart from one price per city). solve() tries both of its asymmetric searches on the second one. Needs the
package and NumPy, and about 3 GB of free memory at 10,000 cities.

Time covers the call only. The peak is that of the process during the call, including the solver's copy of the matrix
(0.8 GB at 10,000 cities), but not NumPy's. Nothing else may run at the same time. Linux only.
"""
import argparse, os, subprocess, sys, time

KINDS = ["symmetric", "asymmetric", "service"]
ap = argparse.ArgumentParser()
ap.add_argument("--cities", type=int, help="only the first N cities, to try the script")
ap.add_argument("--solve", type=float, metavar="SECONDS", help="solve() with this time budget instead of lower_bound()")
ap.add_argument("--child", choices=KINDS)
ap.add_argument("files", nargs="+")
args = ap.parse_args()
if not args.child:
    core = os.environ.get("CORE", "2")
    cities = ["--cities", str(args.cities)] if args.cities else []
    solve = ["--solve", str(args.solve)] if args.solve is not None else []
    failed = False
    for file in args.files:
        for kind in KINDS:
            child = [sys.executable, __file__, "--child", kind, *cities, *solve, file]
            failed |= subprocess.run(["taskset", "-c", core, *child]).returncode != 0
    sys.exit(failed)

import numpy as np
import dashing_salesman as ds

file = args.files[0]
with open(file) as f:
    for line in f:
        if line.startswith("NODE_COORD_SECTION"):
            break
    xy = np.array([line.split()[1:] for line in f if line[:1].isdigit() or line[:1] == " "], float)
xy = xy[: args.cities]
n = len(xy)
rng = np.random.default_rng(18)
service = np.floor(rng.random(n) * 1e6)
costs = np.empty((n, n))
for city in range(n):  # row by row, so that no second matrix is needed
    row = np.floor(np.hypot(*(xy - xy[city]).T) + 0.5)
    if args.child == "asymmetric":
        row = np.floor(row * (1 + 0.3 * rng.random(n)))
    if args.child == "service":
        row += service[city]
    costs[city] = row
instance = ds.Instance.from_matrix(costs)
del costs


def status(name):
    with open("/proc/self/status") as f:
        return next(int(line.split()[1]) for line in f if line.startswith(name)) // 1000


with open("/proc/self/clear_refs", "w") as f:
    f.write("5")  # starts a new peak
before, began = status("VmRSS"), time.perf_counter()
if args.solve is None:
    result = f"bound {instance.lower_bound():.0f}"
else:
    result = f"cost {instance.solve(args.solve).cost:.0f}"
took = time.perf_counter() - began
print(f"{os.path.basename(file)}, {args.child}: {n} cities, {took:.2f} s, {result}, "
      f"peak {status('VmHWM')} MB ({before} MB before the call)", flush=True)
