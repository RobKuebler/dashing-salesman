"""Compares solver variants on the same instances and seeds, one run at a time, on one core.

    uv run --no-project --with numpy measure.py --results FILE.jsonl --budget 10 --seeds 1-5 \
        --variant 'base=COMMAND' --variant 'new=COMMAND' INSTANCE.tsp ...

In a command, {file} {name} {folder} {budget} {seed} {temp} {out} are filled in. It writes the tour to {out} or
{out}.{seed}, as city numbers or as JSON with "tour". Finished runs are skipped, so the same call goes on after a stop.
They are known by the names of variant and instance: a changed command needs a new name or a new results file.
Every single run takes the two locks in LOCKS, so nothing else that takes one of them runs at the same time.
The report gives percent against the first variant: the mean over the seeds of each instance, then over instances.
"""
import argparse, contextlib, fcntl, json, os, re, shlex, statistics, subprocess, sys, tempfile, time
from collections import defaultdict
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.append(str(HERE.parent / "tsp-solver/bench"))
import bench, gate

LOCKS = [Path.home() / ".cache/dashing-salesman-build.lock", Path("/tmp/dashing-salesman-bench.lock")]


def compare(runs, base):
    """{(kind of instance, budget, variant): differences to base in percent, one per instance}"""
    cost = {(r["variant"], r["instance"], r["budget"], r["seed"]): r["cost"] for r in runs}
    pairs = defaultdict(list)
    for (variant, instance, budget, seed), c in cost.items():
        if variant != base and (base, instance, budget, seed) in cost:
            pairs[variant, instance, budget].append(100 * (c / cost[base, instance, budget, seed] - 1))
    groups = defaultdict(list)
    for (variant, instance, budget), differences in pairs.items():
        groups[re.match("[A-Za-z]*", instance)[0], budget, variant].append(statistics.mean(differences))
    return {key: dict(differences=d, mean=statistics.mean(d), median=statistics.median(d),
                      error=statistics.stdev(d) / len(d) ** .5 if len(d) > 1 else float("nan"))
            for key, d in groups.items()}


@contextlib.contextmanager
def alone(locks):
    with contextlib.ExitStack() as stack:  # closing a file gives its lock back
        for path in locks:
            fcntl.flock(stack.enter_context(open(path, "a")), fcntl.LOCK_EX)
        yield


def run(command, file, budget, seed, locks, mode):
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    with tempfile.TemporaryDirectory() as folder:
        out = Path(folder, "tour")
        temp = min(1, max(0.1, 0.1 * budget * 1000 / len(data)))  # the prototype's start temperature
        args = [part.format(file=file, name=file.stem, folder=file.parent, budget=f"{budget:g}", seed=seed, temp=temp, out=out)
                for part in shlex.split(command)]
        with alone(locks):
            load, began = os.getloadavg()[0], time.perf_counter()
            done = subprocess.run(["taskset", "-c", str(bench.CORE), *args], capture_output=True, text=True, timeout=10 * budget + 120)
            wall = time.perf_counter() - began
        if done.returncode:
            sys.exit(f"{args}\n{done.stdout}{done.stderr}")
        text = (out if out.exists() else Path(f"{out}.{seed}")).read_text()
    tour = json.loads(text)["tour"] if text.startswith("{") else [int(c) for c in text.split()]
    log = [line for line in done.stderr.splitlines() if line.startswith(("diag ", "eax start", "eax switch", "n="))]
    return dict(cost=gate.cost_of(data, metric, tour, mode), wall=round(wall, 2), load=load, **({"log": log} if log else {}))


def main():
    p = argparse.ArgumentParser()
    p.add_argument("--results", type=Path, required=True)
    p.add_argument("--budget", type=float, required=True)
    p.add_argument("--seeds", default="1-5", help="first-last")
    p.add_argument("--mode", choices=("tour", *gate.PATHS), default="tour", help="how the commands' results are scored; one results file per mode")
    p.add_argument("--locks", type=Path, nargs="+", default=LOCKS)
    p.add_argument("--variant", action="append", required=True)
    p.add_argument("files", type=Path, nargs="+")
    a = p.parse_args()
    variants = dict(v.split("=", 1) for v in a.variant)
    first, last = map(int, a.seeds.split("-"))
    runs = [json.loads(line) for line in a.results.read_text().splitlines()] if a.results.exists() else []
    done = {(r["variant"], r["instance"], r["budget"], r["seed"]) for r in runs}
    # Variants alternate, so slow drifts of the machine hit all of them.
    for seed in range(first, last + 1):
        for file in a.files:
            for variant, command in variants.items():
                if (variant, file.stem, a.budget, seed) in done:
                    continue
                record = dict(variant=variant, instance=file.stem, budget=a.budget, seed=seed,
                              **run(command, file.resolve(), a.budget, seed, a.locks, a.mode))
                runs.append(record)
                with open(a.results, "a") as f:
                    f.write(json.dumps(record) + "\n")
                time.sleep(0.2)  # lets a waiting build have the lock
    wanted = {file.stem for file in a.files}
    runs = [r for r in runs if r["budget"] == a.budget and r["instance"] in wanted and r["variant"] in variants]
    for name in sorted(wanted & bench.REF.keys()):
        for v in variants:
            excess = [100 * (r["cost"] / bench.REF[name] - 1) for r in runs if (r["variant"], r["instance"]) == (v, name)]
            print(f"{name} {a.budget:g} s {v}: median excess {statistics.median(excess):.3f}% of {len(excess)} seeds")
    for (kind, budget, variant), g in sorted(compare(runs, next(iter(variants))).items()):
        print(f"{kind} {budget:g} s {variant}: mean {g['mean']:+.3f} ± {g['error']:.3f}, median {g['median']:+.3f}, "
              f"better on {sum(d < 0 for d in g['differences'])} of {len(g['differences'])}")


if __name__ == "__main__":
    main()
