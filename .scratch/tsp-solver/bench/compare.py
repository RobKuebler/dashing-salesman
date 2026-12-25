"""Diagnosis for tickets 12 and 20, no gate: runs solvers side by side with the gate's runner.

    night-work/env/new/bin/python compare.py stilt|clusters [--trial]

Uses the wheels of the last night run and the gate's prototypes, so nothing is built. clusters generates its own
instances (portcgen, seeds 1 to 20), none of the benchmark's. Results go to work/compare/PART.jsonl.
"""
import json, math, statistics, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
OUT = HERE / "work/compare"


def paired(runs, new, old):
    """Per instance, mode and budget (stilt: also over seeds): new against old in percent, mean and standard error."""
    costs = {(r["solver"], r["instance"], r["mode"], r["budget"], r["seed"]): r.get("cost") for r in runs}
    groups = {}
    for (solver, instance, mode, budget, seed), cost in costs.items():
        if solver == new and (old, instance, mode, budget, seed) in costs:
            family = instance.split("-")[0]
            groups.setdefault((family, mode, budget), []).append((cost, costs[old, instance, mode, budget, seed]))
    out = []
    for (family, mode, budget), pairs in groups.items():
        diffs = [100 * (a / b - 1) for a, b in pairs if a is not None and b is not None]
        out.append(dict(instance=family, mode=mode, budget=budget, pairs=len(diffs), failed=len(pairs) - len(diffs),
                        worse=sum(d > 0 for d in diffs), mean=statistics.mean(diffs) if diffs else math.nan,
                        error=statistics.stdev(diffs) / len(diffs) ** .5 if len(diffs) > 1 else math.nan))
    return out


def main(part, trial):
    import bench, gate
    night = HERE / "night-work"
    python = {name: night / f"env/{name}/bin/python" for name in ("new", "before27")}
    proto = {kind: HERE / f"gate-work/proto-{commit}/target/release/proto"
             for kind, commit in [*gate.PROTOTYPE.items(), ("mix", gate.ASYM_PROTOTYPE)]}
    locks = [gate.lock(gate.LOCK), gate.lock(HERE / "work/bench.lock")]
    OUT.mkdir(exist_ok=True)
    ctx = dict(proto=proto, tmp=OUT, locks=[f.fileno() for f in locks])
    for warning in gate.busy():
        print("WARNING:", warning, flush=True)

    if part == "stilt":
        solvers = ["proto", "before27", "new"]
        todo = [("stilt1000.20", mode, budget, seed) for seed in range(1, 11)
                for mode, budget in [("tour", 1), ("tour", 10), ("fixed", 10)]]
    else:
        solvers = ["proto", "new"]
        bench.INST = OUT / "inst"
        bench.INST.mkdir(exist_ok=True)
        # The budgets and modes that missed in the gate.
        cells = {10000: [("fixed", 1), ("tour", 1), ("start", 10), ("tour", 60)],
                 31623: [("tour", 10), ("tour", 60)], 100000: [("tour", 60)]}
        todo = []
        for size, found in cells.items():
            for mode, budget in found:
                todo += [(f"C{size}-{seed}", mode, budget, 1) for seed in range(1, 21)]
        for name, size, seed in {(name, *map(int, name[1:].split("-"))) for name, *_ in todo}:
            path = bench.INST / f"{name}.tsp"
            if not path.exists():
                path.write_bytes(subprocess.run([HERE / "work/codes/portcgen", str(size), str(seed)],
                                                capture_output=True, check=True).stdout)
    if trial:
        todo = todo[:1]
    print(len(todo) * len(solvers), "runs,", len(solvers) * sum(t[2] for t in todo) // 60, "minutes of solver time",
          flush=True)

    results = OUT / f"{part}{'-trial' if trial else ''}.jsonl"
    # Resumes after a kill: what has a tour is kept, everything else runs (again).
    done = {}
    if results.exists() and not trial:
        for line in results.read_text().splitlines():
            try:
                rec = json.loads(line)
            except ValueError:  # cut off in the middle of writing
                continue
            if "cost" in rec:
                done[rec["solver"], rec["instance"], rec["mode"], rec["budget"], rec["seed"]] = rec
    runs = []
    with results.open("w") as f:
        for rec in done.values():
            print(json.dumps(rec), file=f, flush=True)
        for name, mode, budget, seed in todo:
            for solver in solvers:
                rec = done.get((solver, name, mode, budget, seed))
                for attempt in range(0 if rec else 2):  # a killed or failed run gets a second try
                    ctx["python"] = python.get(solver)
                    rec = gate.run(ctx, "new" if solver == "before27" else solver, name, mode, budget, seed)
                    rec["solver"] = solver
                    print(solver, name, mode, budget, seed, rec.get("cost", rec.get("error")), flush=True)
                    if "cost" in rec:
                        break
                runs.append(rec)
                if (solver, name, mode, budget, seed) not in done:
                    print(json.dumps(rec), file=f, flush=True)
    for old in solvers[:-1]:
        for row in paired(runs, "new", old):
            print(f"new against {old}: {row['instance']} {row['mode']} {row['budget']} s: {row['mean']:+.3f} "
                  f"± {row['error']:.3f}%, worse in {row['worse']} of {row['pairs']}, failed {row['failed']}")


if __name__ == "__main__":
    main(sys.argv[1], "--trial" in sys.argv)
