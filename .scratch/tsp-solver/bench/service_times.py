"""Cost of solve() on asymmetric matrices with and without a service time per city, for two versions of the package.

    python service_times.py run RUNS.jsonl VERSION [--budget S] [--seeds N] [--service T] FILE ...
    python service_times.py report RUNS.jsonl

Call "run" once per version, each time with that version's wheel installed. VERSION is only a name, such as "before".
A .mat file ("N A", then the rows) is taken as it is. A .tsp file gives two matrices: its rounded distances
("symmetric") and the same with each direction dearer by its own random share of up to 5% ("uneven").

Each matrix is solved as it is, and with a random whole service time of up to T for entering each city. The service
times are taken off the cost again, so both have the same best tour. "report" prints the excess over the cheapest of
all runs on a matrix, in %, by kind of instance. Nothing else may run at the same time.
"""
import argparse, collections, json, os, re

ap = argparse.ArgumentParser()
ap.add_argument("action", choices=["run", "report"])
ap.add_argument("runs")
ap.add_argument("version", nargs="?")
ap.add_argument("files", nargs="*")
ap.add_argument("--budget", type=float, default=1.0)
ap.add_argument("--seeds", type=int, default=2)
ap.add_argument("--service", type=float, default=1000)
args = ap.parse_args()


def matrices(file):
    if file.endswith(".mat"):
        with open(file) as f:
            n = int(f.readline().split()[0])
            words = f.read().split()
        yield "as given", np.array(words[: n * n], float).reshape(n, n)
        return
    with open(file) as f:
        for line in f:
            if line.startswith("NODE_COORD_SECTION"):
                break
        xy = np.array([line.split()[1:] for line in f if line.strip()[:1].isdigit()], float)
    costs = np.floor(np.hypot(*(xy[:, None] - xy).transpose(2, 0, 1)) + 0.5)
    yield "symmetric", costs
    yield "uneven", np.floor(costs * (1 + 0.05 * np.random.default_rng(27).random(costs.shape)))


if args.action == "run":
    import numpy as np
    import dashing_salesman as ds

    with open(args.runs, "a") as out:
        for file in args.files:
            for matrix, costs in matrices(file):
                for service in (0, args.service):
                    times = np.floor(service * np.random.default_rng(1).random(len(costs)))
                    instance = ds.Instance.from_matrix(costs + times)
                    for seed in range(args.seeds):
                        cost = instance.solve(args.budget, seed=seed).cost - times.sum()
                        run = dict(version=args.version, file=os.path.basename(file), matrix=matrix, service=service,
                                   budget=args.budget, seed=seed, cost=cost)
                        print(json.dumps(run), file=out, flush=True)
else:
    with open(args.runs) as f:
        runs = [json.loads(line) for line in f]
    best, excess = {}, collections.defaultdict(list)
    for r in runs:
        key = r["file"], r["matrix"]
        best[key] = min(best.get(key, r["cost"]), r["cost"])
    for r in runs:
        # The file name without the number of cities and all that follows.
        kind = re.match(r"[^.]*?(?=\d*\.)", r["file"])[0]
        lowest = best[r["file"], r["matrix"]]
        key = r["budget"], kind, r["matrix"], r["service"], r["version"]
        excess[key].append(100 * (r["cost"] - lowest) / max(lowest, 1))
    print("budget, kind, matrix, service times up to, version: mean excess, worst, runs above 1%, runs")
    for key, values in sorted(excess.items()):
        print(*key, sep=", ", end=": ")
        print(f"{sum(values) / len(values):.2f}, {max(values):.2f}, {sum(v > 1 for v in values)}, {len(values)}")
