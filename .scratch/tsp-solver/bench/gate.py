"""The release gate for coordinates, for the lower bound, for asymmetric instances, for the exact solve and for several
cores (section 11 of the spec): measures an installed wheel against the prototype, linkern, fast-tsp, the best known
tours and itself on one thread, applies the rules and says for each whether it passed.

    uv run --no-project --with numpy gate.py --wheel WHEEL [--short] [--data DIR] [--work DIR]
                                             [--part coordinates|lower-bound|asymmetric|exact|several-cores]

--data holds what setup.sh made (inst/, exact/ and the linkern binary); nothing is written there. --work gets the fresh
environment, the prototype builds and the results. Runs are always fresh, one at a time, on one core
except in the check for several cores.
"""
import argparse, fcntl, functools, hashlib, json, os, platform, shutil, statistics, subprocess, sys, threading, time, zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.append(str(HERE))  # the children run with -I; appended, so that nothing here shadows the installed wheel
import numpy as np
import bench

LOCK = Path("/tmp/dashing-salesman-bench.lock")  # one per machine, whatever --work and the checkout are
PROTOTYPE = {"tour": "d1d3fbe", "path": "9486fc7"}
PATHS = ("fixed", "start", "free")
ASYM_PROTOTYPE = "dc9f9aa"  # run with --mode mix
ASYM_EXTRA = ["code253", "stilt1000"]  # round trips and paths, no limit
# Judged by the average over these instances: one alone can be 0.8% off either way, whatever the seed. So the first
# round takes one seed on each instead of five.
AVERAGED = {"stilt1000": [f"stilt1000.{seed}" for seed in (20, *range(23, 34))],
            **{name: [f"{name}.{seed}" for seed in (0, *range(601, 612))] for name in ("C10k", "C31k", "C100k")},
            **{name: [f"{name}.{seed}" for seed in range(601, 613)] for name in ("G3k", "G10k")}}  # circuits on a grid
ASYM_LIMIT = {1: 0.35, 10: 0.10}  # median excess in percent on bench.ASYM, by budget
FAST = ["pcb3038", "fnl4461", "xmc10150", "d18512"]  # fast-tsp takes distances up to 65,535 only
EXEMPT = {("linkern", "pla85900"), ("fast-tsp", "pla85900"), ("fast-tsp", "xmc10150"),
          ("proto", "pcb3038"), ("proto", "xmc10150")}  # the circuits G3k and G10k count instead
FIRST, REPEAT = range(1, 6), range(6, 16)
AVERAGED_FIRST = range(1, 2)
BOUND_REF = {**{i: bench.REF[i] for i in bench.SMALL + bench.MID + bench.LARGE},
             "pla33810": 66048945}  # the optimum on the DIMACS page that setup.sh saves as opts.html
BOUND_RULE = "lower bound"
BOUND_PATH_BUDGET = 1  # seconds for the path that a bound in a path mode is compared with
CORES_THREADS, CORES_SEEDS = (1, 4), range(1, 4)
EPS = 1e-9  # a value exactly on a limit passes despite rounding; one unit of cost is far above this


# ---- The rules, as functions on numbers ----

def within_prototype(new, proto):
    """Rules 1 and 3, on median excess in percent."""
    return new <= proto + max(0.10, 0.25 * proto) + EPS


def within_rival(new, rival):
    """Rule 2."""
    return new <= rival + 0.10 + EPS


def members(instance):
    """The instances behind the name in a cell."""
    return AVERAGED.get(instance, [instance])


def first_seeds(instance):
    return AVERAGED_FIRST if instance in AVERAGED else FIRST


MATRICES = [name for i in bench.ASYM + ASYM_EXTRA for name in members(i)]


def cells(short):
    """(instance, mode, budget) of everything the check measures."""
    if short:
        return [("pcb3038", mode, 1) for mode in ("tour", *PATHS)]
    return ([(i, "tour", b) for b in (1, 10, 60) for i in [*bench.SMALL, "C10k", "G3k", "G10k"]]
            + [(i, "tour", b) for b in (10, 60) for i in [*bench.MID, *bench.LARGE, "C31k", "C100k"]]
            + [(i, mode, b) for b in (1, 10) for i in ("E10k.0", "C10k") for mode in PATHS])


def references(instance, mode):
    """What the version under test is compared with."""
    if mode != "tour" or instance in AVERAGED:
        return ["proto"]
    if any(instance in group for group in AVERAGED.values()):
        return ["linkern"]  # its group is compared with the prototype
    return ["proto", "linkern"] + (["fast-tsp"] if instance in FAST else [])


def jobs(todo, seeds):
    """todo is a list of (cell, solvers). Solvers alternate inside each seed, so slow drifts hit all of them."""
    return list(dict.fromkeys((s, name, mode, budget, seed) for seed in seeds for (instance, mode, budget), solvers in todo
                              for name in members(instance) for s in solvers))  # once, also for two cells


def first_jobs(todo):
    """The first round: five seeds, or one on each instance of a group."""
    return [job for seed in FIRST for job in jobs([(c, s) for c, s in todo if seed in first_seeds(c[0])], [seed])]


def evaluate(todo_cells, runs, unavailable=(), others=references):
    """One comparison per cell and reference. runs are records with solver, instance, mode, budget, seed and
    either cost or error; unavailable holds the path modes the version under test does not have."""
    index, best = {}, {}
    for r in runs:
        index[r["solver"], r["instance"], r["mode"], r["budget"], r["seed"]] = r
        if "cost" in r:
            key = r["instance"], r["mode"]
            best[key] = min(best.get(key, r["cost"]), r["cost"])

    def side(solver, cell, seeds):
        """(median excess or None, whether a run gave no valid tour); for a name in AVERAGED the average of the medians"""
        instance, mode, budget = cell
        found = {name: [index.get((solver, name, mode, budget, seed)) for seed in seeds] for name in members(instance)}
        every = [r for records in found.values() for r in records]
        failed = any(r is not None and "cost" not in r for r in every)
        if failed or None in every:
            return None, failed

        def excess(name):
            ref = bench.REF.get(name) if mode == "tour" else None
            ref = best[name, mode] if ref is None else ref  # no optimum known: the best of all runs
            return statistics.median(100 * (r["cost"] / ref - 1) for r in found[name])

        return statistics.mean(map(excess, found)), False

    out = []
    for cell in todo_cells:
        instance, mode, budget = cell
        for other in others(instance, mode):
            within = within_prototype if other == "proto" else within_rival
            c = dict(rule=3 if mode != "tour" else 1 if other == "proto" else 2,
                     instance=instance, mode=mode, budget=budget, other=other)
            out.append(c)
            if mode in unavailable:
                c["status"] = "not available"
                continue
            seeds = first_seeds(instance)
            (new, failed), (theirs, _) = side("new", cell, seeds), side(other, cell, seeds)
            (new2, failed2), (theirs2, _) = side("new", cell, REPEAT), side(other, cell, REPEAT)
            c.update(first=(new, theirs), repeat=(new2, theirs2))
            if mode == "tour" and (other, instance) in EXEMPT:
                c["status"] = "exempt"
            elif failed or failed2:
                c["status"] = "FAILED"  # no tour or an invalid one is a failure, not a missing value
            elif new is None or theirs is None:
                c["status"] = "not evaluated"
            elif within(new, theirs) and None in (new2, theirs2):
                # A better tour or path found by the repeat must not undo the miss that called for it.
                c["status"] = "passed"
            elif new2 is None or theirs2 is None:
                c["status"] = "missed, not repeated"
            else:
                c["status"] = "passed on repeat" if within(new2, theirs2) else "FAILED"
    return out


def misses(comparisons):
    """What rule 4 repeats: both sides of every miss."""
    todo = {}
    for c in comparisons:
        if c["status"] == "missed, not repeated":
            todo.setdefault((c["instance"], c["mode"], c["budget"]), ["new"]).append(c["other"])
    return list(todo.items())


def verdict(rule, comparisons):
    """PASSED only if every comparison of the rule that counts was measured and passed."""
    found = {c["status"] for c in comparisons if c["rule"] == rule and c["status"] != "exempt"}
    if "FAILED" in found:
        return "FAILED"
    if not found or found & {"not evaluated", "missed, not repeated"}:
        return "NOT EVALUATED"
    if "not available" in found:
        return "NOT AVAILABLE"
    return "PASSED"


def measure_with_repeats(todo, judge, measure, runs, short):
    """The first round and the repeats of rule 4. todo is a list of (cell, solvers), judge makes comparisons of records,
    measure runs jobs and appends the records to runs. Returns the new records and the number of repeated cells."""
    start, done = len(runs), set()
    measure(first_jobs(todo))
    repeat = misses(judge(runs[start:]))
    if short and todo[0][0] not in dict(repeat):  # tries the step; a passed cell's verdict does not change
        repeat.append((todo[0][0], ["new", "proto"]))
    while repeat:
        measure(jobs(repeat, REPEAT))
        done |= {cell for cell, _ in repeat}
        # Another round only if a new best tour or path turned an earlier pass into a miss.
        repeat = [(cell, s) for cell, s in misses(judge(runs[start:])) if cell not in done]
    return runs[start:], len(done)


def run_coordinates(meta, todo, measure, runs, unavailable):
    """measure runs jobs and appends the records to runs."""
    def judge(records):
        return evaluate(todo, records, unavailable)

    # A path mode the version lacks is still run for the prototype.
    solvers = [(c, references(c[0], c[1]) + ([] if c[1] in unavailable else ["new"])) for c in todo]
    mine, repeated = measure_with_repeats(solvers, judge, measure, runs, meta["short"])
    return report(meta, judge(mine), mine, repeated)


def bound_cells(short):
    """(instance, mode) of every lower bound the gate calculates. Path modes on E10k.0 and C10k.0."""
    if short:
        return [("pcb3038", mode) for mode in ("tour", *PATHS)]
    return [(i, "tour") for i in BOUND_REF] + [(i, mode) for i in ("E10k.0", "C10k.0") for mode in PATHS]


def evaluate_bounds(todo_cells, runs, paths):
    """runs are records with instance, mode and either cities, bound and wall, or error. paths are runs of the solver:
    no optimal path is known, but a bound above any path is wrong too."""
    index, best = {(r["instance"], r["mode"]): r for r in runs}, {}
    for r in paths:
        if "cost" in r:
            key = r["instance"], r["mode"]
            best[key] = min(best.get(key, r["cost"]), r["cost"])
    out = []
    for instance, mode in todo_cells:
        c = dict(rule=BOUND_RULE, instance=instance, mode=mode, why="", status="not evaluated")
        out.append(c)
        run, ref = index.get((instance, mode)), BOUND_REF[instance] if mode == "tour" else best.get((instance, mode))
        if run is None:
            continue
        if "error" in run:
            c.update(status="FAILED", why="no bound")
            continue
        bound, wall, cities = run["bound"], run["wall"], run["cities"]
        c.update(bound=bound, wall=wall, limit=1 if cities <= 10_150 else 10, ref=ref)
        why = ["too slow"] if wall > c["limit"] else []
        if ref is not None:
            c["gap"] = 100 * (ref / bound - 1) if bound > 0 else float("inf")
            if not bound <= ref:  # also if it is NaN
                why.append("above a known tour or path")
            elif mode == "tour" and not c["gap"] <= (2 if instance == "xmc10150" else 1) + EPS:
                why.append("gap too large")
        c["why"] = ", ".join(why)
        c["status"] = "FAILED" if why else "not evaluated" if ref is None else "passed"
    return out


def cores_cells(short):
    """(instance, mode, budget) of the check for several cores. Below 10,000 cities the solver uses only one."""
    if short:
        return [("E10k.0", mode, 1) for mode in ("tour", *PATHS)]
    return [(i, mode, 10) for i in ("E100k.0", "pla85900") for mode in ("tour", *PATHS)]


def evaluate_cores(todo_cells, runs):
    """One comparison per cell: the median cost with 4 threads must be lower than with 1. Every mode is a rule of its
    own. runs are records with instance, mode, budget, threads, seed and either cost or error."""
    index, out = {(r["instance"], r["mode"], r["budget"], r["threads"], r["seed"]): r for r in runs}, []
    for cell in todo_cells:
        instance, mode, budget = cell
        c = dict(rule=mode, instance=instance, mode=mode, budget=budget, medians=(None, None), status="not evaluated")
        out.append(c)
        sides = [[index.get((*cell, threads, seed)) for seed in CORES_SEEDS] for threads in CORES_THREADS]
        found = [r for side in sides for r in side]
        if any(r is not None and "cost" not in r for r in found):
            c["status"] = "FAILED"  # both sides are the version under test, so no tour is its failure
        elif None not in found:
            one, several = c["medians"] = tuple(statistics.median(r["cost"] for r in side) for side in sides)
            c["status"] = "passed" if several < one else "FAILED"
    return out


def cost_of(data, metric, order, mode):
    """The scorer's cost of a tour, or of a path with the ends its mode prescribes."""
    closed = bench.score(data, metric, order)  # raises unless every city is there once
    if mode == "tour":
        return closed
    first, last = order[0], order[-1]
    if mode in ("fixed", "start") and first != 0:
        raise ValueError("does not start at the first city")
    if mode == "fixed" and last != len(data) - 1:
        raise ValueError("does not end at the last city")
    back = data[last, first] if metric == "ATSP" else bench.rounded(np.hypot(*(data[first] - data[last])), metric)
    return closed - int(back)


# ---- The asymmetric gate ----

def file_of(name):
    return f"{name}.mat" if name in MATRICES else f"{name}.tsp"


def asym_cells(short):
    if short:
        return [("ftv170", "tour", 1)] + [("code253", mode, 1) for mode in ("tour", *PATHS)]
    return ([(i, "tour", b) for b in ASYM_LIMIT for i in bench.ASYM]
            + [(i, mode, b) for b in ASYM_LIMIT for i in ASYM_EXTRA for mode in ("tour", *PATHS)])


def evaluate_asym(todo_cells, runs):
    """Rule 1: on bench.ASYM at most the limit, and no worse than the prototype. Rule 2: on the others, no worse than
    the prototype. A miss against the prototype is repeated like any other; the limit is judged on the first five seeds."""
    out = evaluate(todo_cells, runs, others=lambda instance, mode: ["proto"])
    for c in list(out):
        c["rule"] = 1 if c["instance"] in bench.ASYM else 2
        if c["rule"] == 2:
            continue
        cell = c["instance"], c["mode"], c["budget"]
        new, limit = c["first"][0], ASYM_LIMIT.get(c["budget"])
        broken = any(r["solver"] == "new" and r["seed"] in FIRST and "cost" not in r
                     and (r["instance"], r["mode"], r["budget"]) == cell for r in runs)
        status = ("FAILED" if broken else "not evaluated" if new is None or limit is None
                  else "passed" if new <= limit + EPS else "FAILED")
        out.append({**c, "other": "limit", "first": (new, limit), "repeat": (None, None), "status": status})
    return out


def report_asym(meta, comparisons, runs, repeated):
    lines = head(meta, "asymmetric instances")
    lines += [f"Prototype {ASYM_PROTOTYPE} with --mode mix.", ""]
    lines += measurements(comparisons, runs, repeated)
    names = {1: "within the limit and no worse than the prototype",
             2: "code253, and stilt1000 on average, no worse than the prototype"}
    return conclude(meta, lines, comparisons, names, "asymmetric instances")


def run_asym(meta, todo, measure, runs):
    """measure runs jobs and appends the records to runs."""
    mine, repeated = measure_with_repeats([(c, ["proto", "new"]) for c in todo], lambda records: evaluate_asym(todo, records),
                                   measure, runs, meta["short"])
    return report_asym(meta, evaluate_asym(todo, mine), mine, repeated)


# ---- The exact solve ----

EXACT_BUDGET, GOAL_BUDGET = 10, 60  # seconds, including the start
# (symmetric, cities from, cities to, instances, proven at least): the table in section 11
GROUPS = [(True, 0, 107, 55, 51), (True, 108, 160, 19, 14),
          (False, 0, 60, 13, 10), (False, 61, 107, 26, 20), (False, 253, 443, 6, 4)]
GOAL_FILES = ["pr76.tsp", "kroB150.tsp", "kroA200.tsp"]  # and the asymmetric ones with 100 to 200 cities


def exact_rows(short):
    """The instances of exact.tsv: file, cities, reference cost and whether that is optimal."""
    header, *lines = (HERE / "exact.tsv").read_text().splitlines()
    rows = [dict(zip(header.split("\t"), line.split("\t"))) for line in lines]
    for r in rows:
        r.update(cities=int(r["cities"]), reference=int(r["reference"]), optimal=r["optimal"] == "yes")
    return [r for r in rows if not short or r["file"] in ("berlin52.tsp", "br17.mat")]


def wrong_in(row, r):
    """What a run claims that cannot be true. Without an optimum, the reference is the cost of a known tour."""
    reference = row["reference"]
    return ", ".join(why for why, found in [
        ("the cost is not that of the tour", r["reported"] != r["cost"]),
        ("bound above the reference", not r["bound"] <= reference),  # also if it is NaN
        ("bound above its own tour", not r["bound"] <= r["cost"]),
        ("tour below the optimum", row["optimal"] and r["cost"] < reference),
        ("wrong proof", r["proven"] and r["cost"] > reference),
    ] if found)


def proves(row, r, budget):
    return "error" not in r and r["proven"] and r["wall"] <= budget and not wrong_in(row, r)


def is_goal(row, r):
    return row["file"] in GOAL_FILES or not r["symmetric"] and 100 <= row["cities"] <= 200


def evaluate_exact(rows, runs):
    """Rule 1: nothing wrong, one entry per instance; a run at the goals' budget adds one only if it is wrong. Rules 2
    to 6: the groups, proven within EXACT_BUDGET. A group that is not complete is not evaluated."""
    first = {r["instance"]: r for r in runs if not r["goal"]}
    by_file = {row["file"]: row for row in rows}
    out = []
    for row in rows:
        r = first.get(row["file"])
        c = dict(rule=1, instance=row["file"], why="", status="not evaluated")
        out.append(c)
        if r is not None:
            c["why"] = "no valid tour" if "error" in r else wrong_in(row, r)
            c["status"] = "FAILED" if c["why"] else "passed"
    for r in runs:
        if r["goal"] and "error" not in r and (why := wrong_in(by_file[r["instance"]], r)):
            out.append(dict(rule=1, instance=r["instance"], why=why, status="FAILED"))
    for rule, (symmetric, low, high, size, least) in enumerate(GROUPS, 2):
        found = [(row, first[row["file"]]) for row in rows if row["file"] in first and low <= row["cities"] <= high
                 and first[row["file"]]["symmetric"] == symmetric]
        proven = sum(proves(row, r, EXACT_BUDGET) for row, r in found)
        status = "not evaluated" if len(found) != size else "passed" if proven >= least else "FAILED"
        out.append(dict(rule=rule, symmetric=symmetric, low=low, high=high, size=size, least=least, found=len(found),
                        proven=proven, status=status))
    return out


def report_exact(meta, rows, comparisons, runs):
    lines = head(meta, "exact solve")
    lines += ["One run per instance, the time includes the start. References: exact.tsv.", "",
              "| Instance | Cities | Budget | Time | Cost | Bound | Reference | Proven | Wrong |",
              "|---|---|---|---|---|---|---|---|---|"]
    by_file = {row["file"]: row for row in rows}
    for r in runs:
        row = by_file[r["instance"]]
        values = ([f"{r['wall']:.2f} s", f"{r['cost']}", f"{r['bound']:.0f}"] if "error" not in r else ["-"] * 3)
        lines.append(f"| {r['instance']} | {row['cities']} | {r['budget']} s | {values[0]} | {values[1]} | {values[2]} | "
                     f"{row['reference']}{'' if row['optimal'] else '*'} | {'yes' if r.get('proven') else 'no'} | "
                     f"{'-' if 'error' in r else wrong_in(row, r)} |")
    lines += ["", "\\* not known to be optimal: a tour with this cost exists."]
    groups = [c for c in comparisons if c["rule"] > 1]
    lines += ["", "| Rule | Instances | Cities | Proven | At least | Result |", "|---|---|---|---|---|---|"]
    for c in groups:
        lines.append(f"| {c['rule']} | {'symmetric' if c['symmetric'] else 'asymmetric'}, {c['found']} of {c['size']} "
                     f"measured | {c['low']} to {c['high']} | {c['proven']} | {c['least']} | {c['status']} |")
    # A proof within the gate's budget also is one within the goals'.
    first = {r["instance"]: r for r in runs if not r["goal"]}
    later = {r["instance"]: r for r in runs if r["goal"]}
    goals = [row for row in rows if row["file"] in first and is_goal(row, first[row["file"]])]
    met = [row["file"] for row in goals if proves(row, first[row["file"]], EXACT_BUDGET)
           or row["file"] in later and proves(row, later[row["file"]], GOAL_BUDGET)]
    lines += ["", f"Goals, which do not block: {len(met)} of {len(goals)} proven within {GOAL_BUDGET} s (pr76, kroB150, "
              "kroA200 and the asymmetric ones with 100 to 200 cities). Open: "
              + (", ".join(row["file"] for row in goals if row["file"] not in met) or "none") + "."]
    late = [r for r in runs if "error" not in r and r["wall"] > 1.05 * r["budget"] + 0.2]
    if late:
        lines += ["", f"**WARNING:** {len(late)} runs took longer than their budget, the worst "
                  f"{max(r['wall'] / r['budget'] for r in late):.2f} times. A proof after {EXACT_BUDGET} s does not count."]
    errors = [r for r in runs if "error" in r]
    if errors:
        lines += ["", f"{len(errors)} runs without a valid tour:"]
        lines += [f"- {r['instance']} {r['budget']} s: " + " ".join(r["error"].split()) for r in errors]
    lines += [""]
    names = {1: "no wrong proof and no bound above a known optimum"}
    for c in groups:
        names[c["rule"]] = (f"{'symmetric' if c['symmetric'] else 'asymmetric'} {c['low']} to {c['high']} cities, at "
                            f"least {c['least']} of {c['size']} proven")
    return conclude(meta, lines, comparisons, names, "the exact solve")


def run_exact(meta, rows, solve):
    """solve(row, budget, goal) gives the record of one run."""
    short = meta["short"]
    budget = meta["budget"] if short else EXACT_BUDGET
    runs = [solve(row, budget, False) for row in rows]
    again = [row for row, r in zip(rows, runs) if is_goal(row, r) and not proves(row, r, EXACT_BUDGET)]
    if short:
        again = rows[:1]  # tries the step
    runs += [solve(row, budget if short else GOAL_BUDGET, True) for row in again]
    return report_exact(meta, rows, evaluate_exact(rows, runs), runs)


def load_exact(folder, file):
    """bench.load for a file of the exact gate."""
    old, bench.INST = bench.INST, folder
    try:
        return bench.load(Path(file).stem)
    finally:
        bench.INST = old


def solve_one(ctx, row, budget, goal):
    out = ctx["tmp"] / "exact"
    out.unlink(missing_ok=True)
    data, metric = load_exact(ctx["exact"], row["file"])
    rec = dict(solver="exact", instance=row["file"], mode="tour", budget=budget, goal=goal,
               symmetric=metric != "ATSP" or bool(np.array_equal(data, data.T)))
    try:
        p = subprocess.run(["taskset", "-c", str(bench.CORE), str(ctx["python"]), "-I", __file__, "exact-child",
                            str(ctx["exact"]), row["file"], str(budget), str(out)], cwd=ctx["tmp"],
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
                           timeout=2 * budget + 60, pass_fds=ctx["locks"])
        if p.returncode or not out.exists():
            raise ValueError(f"no tour; exit {p.returncode}: {(p.stdout + p.stderr)[-300:]}")
        found = json.loads(out.read_text())
        rec["cost"] = cost_of(data, metric, found.pop("tour"), "tour")
        rec.update(found)
    except Exception as e:  # an unattended run must go on
        rec["error"] = repr(e)
    rec["load1"] = os.getloadavg()[0]
    return rec


def exact_child(folder, file, budget, out):
    """Runs one exact solve; only the call is timed."""
    instance = instance_of(installed(), *load_exact(Path(folder), file), "tour")
    t0 = time.perf_counter()
    result = instance.solve_exact(time_budget=float(budget))
    wall = time.perf_counter() - t0
    order = np.asarray(result.order)
    assert order.dtype.kind in "iu", f"the order holds {order.dtype}"
    Path(out).write_text(json.dumps(dict(wall=wall, tour=order.tolist(), reported=result.cost,
                                         bound=result.lower_bound, proven=result.proven_optimal)))


# ---- In the fresh environment: python -I gate.py probe | child ... ----

def installed():
    """Imports the package under test and makes sure that it is the environment's own."""
    import dashing_salesman
    file = Path(dashing_salesman.__file__).resolve()
    assert file.is_relative_to(Path(sys.prefix).resolve()), f"imported {file}, outside {sys.prefix}"
    return dashing_salesman


def instance_of(ds, data, metric, mode):
    ends = {"tour": {}, "free": {"path": True}, "start": {"path": True, "start": 0},
            "fixed": {"path": True, "start": 0, "end": len(data) - 1}}[mode]
    if metric == "ATSP":
        return ds.Instance.from_matrix(data, **ends)
    return ds.Instance.from_coordinates(data, metric={"EUC_2D": "rounded", "CEIL_2D": "rounded_up"}[metric], **ends)


def probe():
    import importlib.metadata, sysconfig
    ds, unavailable = installed(), []
    xy = np.random.default_rng(1).integers(0, 1000, (20, 2)).astype(float)
    for mode in PATHS:
        try:
            instance_of(ds, xy, "EUC_2D", mode).solve(0.1, threads=1)
        except ValueError as e:  # any other error shows up in the runs, as a failure
            if "cannot handle paths" in str(e):
                unavailable.append(mode)
        except Exception:
            pass
    print(json.dumps(dict(file=str(Path(ds.__file__).resolve()), site=sysconfig.get_paths()["platlib"],
                          version=importlib.metadata.version("dashing-salesman"), unavailable=unavailable)))


def child(solver, inst, name, mode, budget, seed, out, threads=1):
    """Runs one solver that is a Python package; only the call from coordinates or matrix to tour is timed."""
    bench.INST = Path(inst)
    budget, seed = float(budget), int(seed)
    data, metric = bench.load(name)
    if solver == "new":
        ds = installed()
        t0 = time.perf_counter()
        order = instance_of(ds, data, metric, mode).solve(budget, seed=seed, threads=int(threads)).order
    else:
        import fast_tsp
        matrix = bench.full_matrix(data, metric, np.uint16)
        t0 = time.perf_counter()
        order = fast_tsp.find_tour(matrix, duration_seconds=budget, max_threads=1, seed=seed)
    wall = time.perf_counter() - t0
    order = np.asarray(order)
    assert order.dtype.kind in "iu", f"the order holds {order.dtype}"
    Path(out).write_text(json.dumps(dict(wall=wall, tour=order.tolist())))


def bound_child(inst, name, mode, out):
    """Calculates one lower bound; only the call is timed."""
    bench.INST = Path(inst)
    instance = instance_of(installed(), *bench.load(name), mode)
    t0 = time.perf_counter()
    bound = instance.lower_bound()
    Path(out).write_text(json.dumps(dict(wall=time.perf_counter() - t0, bound=bound)))


# ---- Running ----

def lock(path, mode="a"):
    """Holds the file until the process ends, however it ends; the file may stay, the lock cannot."""
    f = open(path, mode)
    try:
        fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit(f"Another benchmark is running (lock {path}). Not starting.")
    return f


def busy():
    """What else is using the machine, as warnings."""
    def ticks():
        found = {}
        for p in Path("/proc").iterdir():
            if p.name.isdigit() and int(p.name) != os.getpid():
                try:
                    text = (p / "stat").read_text()
                except OSError:
                    continue
                rest = text[text.rindex(")") + 2:].split()
                found[p.name] = text[text.index("(") + 1:text.rindex(")")], int(rest[11]) + int(rest[12])
        return found

    before = ticks()
    time.sleep(2)
    warnings = []
    for pid, (name, t) in ticks().items():
        share = (t - before.get(pid, (name, t))[1]) / os.sysconf("SC_CLK_TCK") / 2
        if share > 0.2 or name in ("linkern", "LKH", "proto", "cargo", "rustc", "cc1", "cc1plus", "maturin"):
            warnings.append(f"process {pid} ({name}) uses {share:.0%} of a core")
    if os.getloadavg()[0] > 1:
        warnings.append(f"load average {os.getloadavg()[0]:.2f}")
    return warnings


def call(cmd, **kw):
    p = subprocess.run([str(c) for c in cmd], capture_output=True, **kw)
    if p.returncode:
        sys.exit(f"FAILED: {' '.join(map(str, cmd))}\n{p.stderr.decode(errors='replace')[-3000:]}")
    return p.stdout


def build_prototype(commit, work):
    """A portable release build of the prototype as of that commit, from its own copy of the sources."""
    src = work / f"proto-{commit}"
    shutil.rmtree(src, ignore_errors=True)
    src.mkdir()
    # From the repository's root: started in a subfolder, git archive gives an empty archive without an error.
    root = call(["git", "-C", HERE, "rev-parse", "--show-toplevel"]).decode().strip()
    tar = call(["git", "-C", root, "archive", f"{commit}:.scratch/tsp-solver/prototype-core-search"])
    call(["tar", "-x", "-C", src], input=tar)
    if not (src / "Cargo.toml").is_file():  # cargo would build the surrounding project instead
        sys.exit(f"FAILED: commit {commit} has no prototype")
    # CARGO_ENCODED_RUSTFLAGS overrides every other source of flags, such as -C target-cpu=native.
    env = {**os.environ, "CARGO_ENCODED_RUSTFLAGS": "", "CARGO_TARGET_DIR": str(src / "target")}
    env.pop("CARGO_BUILD_TARGET", None)
    print(f"Building the prototype of {commit} ...", flush=True)
    p = subprocess.run(["cargo", "build", "--release", "--locked", "--offline"], cwd=src, env=env)
    if p.returncode or not (src / "target/release/proto").is_file():
        sys.exit(f"FAILED: the prototype of commit {commit} no longer builds (cargo output above).")
    return src / "target/release/proto"


def install(wheel, work):
    """A fresh environment with the wheel and fast-tsp. Returns its Python and what the probe found."""
    env = work / "env"
    shutil.rmtree(env, ignore_errors=True)
    call(["uv", "venv", "--python", sys.executable, env])
    python = env / "bin/python"
    # From uv's cache only; `uv pip install fast-tsp==0.2.3 numpy` in any environment fills it.
    call(["uv", "pip", "install", "--offline", "--reinstall-package", "dashing-salesman",
          "-p", python, wheel, "fast-tsp==0.2.3"])
    found = json.loads(call([python, "-I", __file__, "probe"]))
    check_installed(wheel, found)
    return python, found


def check_installed(wheel, found):
    """What gets imported holds the very bytes of the wheel."""
    with zipfile.ZipFile(wheel) as z:
        names = [n for n in z.namelist() if ".dist-info/" not in n and not n.endswith("/")]
        files = {Path(found["site"], n).resolve(): z.read(n) for n in names}
    if Path(found["file"]) not in files or any(not f.is_file() or f.read_bytes() != b for f, b in files.items()):
        sys.exit(f"FAILED: the imported package ({found['file']}) is not the one in {wheel}")


def array_flags(budget, n):
    """Solver proto-array of bench.py."""
    return ["--cand", 8, "--quad", 2, "--breadth", "8,8,3", "--kick", "walk", "--steps", 10,
            "--temp", min(1, max(0.1, 0.1 * budget * 1000 / n)), "--aim", 8, "--runs", 1,
            "--ascent", 100, "--step", 1, "--decay", 0.01, "--hop", 0.6, "--repair", 0]


@functools.lru_cache(maxsize=None)
def load(name):
    return bench.load(name)


def run(ctx, solver, name, mode, budget, seed, threads=None):
    """With threads, the version under test may use every core, also with one thread, so that both sides are alike."""
    out, path = ctx["tmp"] / "tour", bench.INST / file_of(name)
    out.unlink(missing_ok=True)
    data, metric = load(name)
    slack = 0
    if solver == "linkern":
        cmd = [ctx["linkern"], "-Q", "-s", seed, "-t", budget, "-R", 2_000_000_000, "-o", out, path]
    elif solver == "proto" and name in MATRICES:
        cmd = ["prlimit", "--as=1500000000", ctx["proto"]["mix"], path, "--budget", budget, "--seed", seed,
               "--out", out, "--cand", 8, "--mode", "mix"]
        if mode != "tour":
            cmd += ["--path", mode, "--s", 0, "--e", len(data) - 1]
    elif solver == "proto":
        cmd = ["prlimit", "--as=1500000000", ctx["proto"]["tour" if mode == "tour" else "path"], path,
               "--budget", budget, "--seed", seed, "--out", out, *array_flags(budget, len(data))]
        if mode != "tour":
            cmd += ["--path", mode, "--s", 0, "--e", len(data) - 1]
    else:
        cmd = [ctx["python"], "-I", __file__, "child", solver, bench.INST, name, mode, budget, seed, out, threads or 1]
        slack = 60  # untimed imports and matrix building
    rec = dict(solver=solver, instance=name, mode=mode, budget=budget, seed=seed)
    pin = ["taskset", "-c", str(bench.CORE)]
    if threads:
        rec["threads"], pin = threads, []
    stop, mhz = threading.Event(), []
    sampler = threading.Thread(target=bench.sample_mhz, args=(stop, mhz), daemon=True)
    sampler.start()
    t0 = time.perf_counter()
    try:
        # The solver inherits the locks: should the runner be killed, none starts while this one still runs.
        p = subprocess.run([*pin, *map(str, cmd)], cwd=ctx["tmp"],
                           stdin=subprocess.DEVNULL, capture_output=True, text=True, errors="replace",
                           timeout=2 * budget + slack, pass_fds=ctx["locks"])
        rec["wall"] = time.perf_counter() - t0
        if p.returncode or not out.exists():
            raise ValueError(f"no tour; exit {p.returncode}: {(p.stdout + p.stderr)[-300:]}")
        if solver == "linkern":
            tour = [int(line.split()[0]) for line in out.read_text().splitlines()[1:]]
        elif solver == "proto":
            tour = [int(x) for x in out.read_text().split()]
        else:
            j = json.loads(out.read_text())
            rec["wall"], tour = j["wall"], j["tour"]
            if rec["wall"] > 2 * budget:
                raise ValueError("no tour by twice the budget")
        rec["cost"] = cost_of(data, metric, tour, mode)
    except subprocess.TimeoutExpired:
        rec["error"] = "no tour by twice the budget"
    except Exception as e:  # an unattended run must go on
        rec["error"] = repr(e)
    finally:
        stop.set()
        sampler.join()
    rec.setdefault("wall", time.perf_counter() - t0)
    rec["mhz"] = round(statistics.mean(mhz)) if mhz and pin else None  # sampled on that one core only
    rec["load1"] = os.getloadavg()[0]
    return rec


def run_bound(ctx, name, mode):
    out = ctx["tmp"] / "bound"
    out.unlink(missing_ok=True)
    rec = dict(solver="lower_bound", instance=name, mode=mode, cities=len(load(name)[0]))
    try:
        p = subprocess.run(["taskset", "-c", str(bench.CORE), str(ctx["python"]), "-I", __file__, "bound-child",
                            str(bench.INST), name, mode, str(out)], cwd=ctx["tmp"], stdin=subprocess.DEVNULL,
                           capture_output=True, text=True, errors="replace", timeout=120, pass_fds=ctx["locks"])
        if p.returncode or not out.exists():
            raise ValueError(f"no bound; exit {p.returncode}: {(p.stdout + p.stderr)[-300:]}")
        rec.update(json.loads(out.read_text()))
    except Exception as e:  # an unattended run must go on
        rec["error"] = repr(e)
    rec["load1"] = os.getloadavg()[0]
    return rec


def head(meta, part, cores=f"core {bench.CORE}"):
    lines = [f"# Gate check, {part}, {meta['date']}", ""]
    if meta["short"]:
        lines += ["**SHORT MODE: a trial of the script, not a gate result.**", ""]
    lines += [f"Version {meta['version']}, wheel `{meta['wheel']}` (sha256 {meta['sha256'][:16]}). "
              f"{meta['machine']}, {cores}. Runner at {meta['runner']}."]
    if meta["busy"]:
        lines += ["", "**The machine was busy at the start:** " + "; ".join(meta["busy"])]
    return lines + [""]


def report_bounds(meta, comparisons, runs):
    lines = head(meta, "lower bound")
    lines += [f"The gap is to the optimal or best known tour. In path modes it is to a path found in {BOUND_PATH_BUDGET} s, "
              "and not judged.", "",
              "| Instance | Mode | Time | At most | Bound | Tour or path | Gap | Result |", "|---|---|---|---|---|---|---|---|"]
    show = lambda x, form: "-" if x is None else format(x, form)
    for c in comparisons:
        result = c["status"] + (f": {c['why']}" if c["why"] else "")
        lines.append(f"| {c['instance']} | {c['mode']} | {show(c.get('wall'), '.2f')} s | {show(c.get('limit'), '')} s | "
                     f"{show(c.get('bound'), '.0f')} | {show(c.get('ref'), '')} | {show(c.get('gap'), '.2f')}% | {result} |")
    errors = [r for r in runs if "error" in r]
    if errors:
        lines += ["", f"{len(errors)} failed runs:"]
        lines += [f"- {r['solver']} {r['instance']} {r['mode']}: " + " ".join(r["error"].split()) for r in errors]
    found = verdict(BOUND_RULE, comparisons)
    overall = "no gate verdict (short mode)" if meta["short"] else found
    lines += ["", f"**Gate for the lower bound: {overall}**"]
    return "\n".join(lines) + "\n", not meta["short"] and found == "PASSED"


def report_cores(meta, comparisons, runs):
    one, several = CORES_THREADS
    lines = head(meta, "several cores", "all cores, also with one thread")
    lines += [f"Median cost over {len(CORES_SEEDS)} seeds.", "",
              f"| Instance | Mode | Budget | {one} thread | {several} threads | Difference | Result |",
              "|---|---|---|---|---|---|---|"]
    for c in comparisons:
        a, b = c["medians"]
        numbers = "- | - | -" if a is None else f"{a:.0f} | {b:.0f} | {100 * (b / a - 1):+.3f}%"
        lines.append(f"| {c['instance']} | {c['mode']} | {c['budget']} s | {numbers} | {c['status']} |")
    lines += overruns(runs)
    errors = [r for r in runs if "error" in r]
    if errors:
        lines += ["", f"{len(errors)} runs without a valid tour:"]
        lines += [f"- {r['instance']} {r['mode']}, threads {r['threads']}, seed {r['seed']}: " + " ".join(r["error"].split())
                  for r in errors]
    lines.append("")
    # Without path modes in cores_cells, the round trips decide alone.
    names = {c["mode"]: f"lower median cost with {several} threads than with {one}" for c in comparisons}
    return conclude(meta, lines, comparisons, names, "several cores")


def report(meta, comparisons, runs, repeated):
    lines = head(meta, "coordinates")
    lines += [f"Prototype {PROTOTYPE['tour']}, paths {PROTOTYPE['path']}.", ""]
    lines += measurements(comparisons, runs, repeated)
    names = {1: "no worse than the prototype, clustered instances and circuits on average",
             2: "level with linkern and fast-tsp", 3: "path modes"}
    return conclude(meta, lines, comparisons, names, "coordinates")


def overruns(runs):
    late = [r for r in runs if r["solver"] == "new" and r["wall"] > 1.05 * r["budget"] + 0.2]
    if not late:
        return []
    return ["", f"**WARNING:** {len(late)} runs of the version under test took longer than their budget, "
            f"the worst {max(r['wall'] / r['budget'] for r in late):.2f} times. No rule covers this."]


def measurements(comparisons, runs, repeated):
    judged = {c["instance"] for c in comparisons}
    lines = [f"{name}: average over {len(group)} instances, one seed each; after a miss, ten new seeds each."
             for name, group in AVERAGED.items() if name in judged]
    lines += ["The others:"] * bool(lines)
    lines += ["Median excess in percent over five seeds; after a miss, over ten new ones.", "",
             "| Rule | Instance | Mode | Budget | Against | New | Theirs | New, repeat | Theirs, repeat | Result |",
             "|---|---|---|---|---|---|---|---|---|---|"]
    number = lambda x: "-" if x is None else f"{x:.3f}"
    for c in sorted(comparisons, key=lambda c: c["rule"]):
        values = [number(x) for pair in ("first", "repeat") for x in c.get(pair, (None, None))]
        lines.append(f"| {c['rule']} | {c['instance']} | {c['mode']} | {c['budget']} s | {c['other']} | "
                     f"{' | '.join(values)} | {c['status']} |")
    exempt = [c for c in comparisons if c["status"] == "exempt" and None not in c["first"]]
    if exempt:
        lines += ["", "Exemptions, points we trail by (negative: we lead): "
                  + ", ".join(f"{c['instance']} {c['budget']} s against {c['other']} {c['first'][0] - c['first'][1]:.3f}"
                              for c in exempt)]
    lines += overruns(runs)
    errors = [r for r in runs if "error" in r]
    if errors:
        lines += ["", f"{len(errors)} runs without a valid tour:"]
        lines += [f"- {r['solver']} {r['instance']} {r['mode']} {r['budget']} s seed {r['seed']}: "
                  + " ".join(r["error"].split()) for r in errors[:20]]
    lines += ["", f"Rule 4, cases (instance, mode, budget) repeated with ten new seeds: {repeated}.", ""]
    return lines


def conclude(meta, lines, comparisons, names, part):
    short = meta["short"]
    verdicts = {rule: verdict(rule, comparisons) for rule in names}
    lines += [f"- Rule {rule}, {names[rule]}: **{v}**" + (" (short mode, not a gate result)" if short else "")
              for rule, v in verdicts.items()]
    passed = not short and all(v == "PASSED" for v in verdicts.values())
    overall = "no gate verdict (short mode)" if short else "PASSED" if passed else "NOT PASSED"
    lines += ["", f"**Gate for {part}: {overall}**"]
    return "\n".join(lines) + "\n", passed


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--wheel", type=Path, required=True, help="the version under test")
    ap.add_argument("--data", type=Path, default=HERE / "work", help="setup.sh's folder, only read (default: %(default)s)")
    ap.add_argument("--work", type=Path, default=HERE / "gate-work", help="default: %(default)s")
    ap.add_argument("--part", choices=("coordinates", "lower-bound", "asymmetric", "exact", "several-cores"),
                    help="only this part (default: all)")
    ap.add_argument("--short", action="store_true", help="one small instance, 1 s: tries every step, proves nothing")
    ap.add_argument("--budget", type=float, help="with --short only: seconds instead of 1")
    args = ap.parse_args()
    if args.budget is not None and not args.short:
        ap.error("--budget only works with --short; the gate's budgets are fixed")
    wheel, data, work = args.wheel.resolve(), args.data.resolve(), args.work.resolve()
    if data == work or data in work.parents or work in data.parents:
        sys.exit("--work and --data must not contain each other: nothing may be written into --data")
    todo = cells(args.short) if args.part in (None, "coordinates") else []
    todo_bounds = bound_cells(args.short) if args.part in (None, "lower-bound") else []
    todo_asym = asym_cells(args.short) if args.part in (None, "asymmetric") else []
    todo_exact = exact_rows(args.short) if args.part in (None, "exact") else []
    todo_cores = cores_cells(args.short) if args.part in (None, "several-cores") else []
    if args.budget is not None:
        todo = [(i, mode, args.budget) for i, mode, _ in todo]
        todo_asym = [(i, mode, args.budget) for i, mode, _ in todo_asym]
        todo_cores = [(i, mode, args.budget) for i, mode, _ in todo_cores]
    instances = sorted({name for c in todo + todo_bounds + todo_asym + todo_cores for name in members(c[0])})
    linkern = data / "concorde/concorde/LINKERN/linkern"
    missing = [p for p in [wheel, *([linkern] if todo else []), *(data / "inst" / file_of(i) for i in instances),
                           *(data / "exact" / r["file"] for r in todo_exact)] if not p.is_file()]
    if missing:
        sys.exit("Missing (run setup.sh, or pass --data):\n" + "\n".join(map(str, missing)))

    locks = [lock(LOCK)]
    if (data / "bench.lock").exists():  # the older scripts' lock; opened for reading, so nothing is written
        locks.append(lock(data / "bench.lock", "r"))
    warnings = busy()
    for w in warnings:
        print("WARNING, the machine is busy:", w, flush=True)

    # The work folder gets deleted from, so it must be ours.
    if work.exists() and any(work.iterdir()) and not (work / ".gate-work").exists():
        sys.exit(f"{work} is not empty and not a work folder of this script")
    for d in (work / "tmp", work / "inst", work / "results"):
        d.mkdir(parents=True, exist_ok=True)
    (work / ".gate-work").touch()
    # Solvers get copies, checked against the committed checksums.
    sums = dict(line.split()[::-1] for line in (HERE / "INSTANCES.sha256").read_text().splitlines())
    for i in instances:
        copy = Path(shutil.copyfile(data / "inst" / file_of(i), work / "inst" / file_of(i)))
        if hashlib.sha256(copy.read_bytes()).hexdigest() != sums[file_of(i)]:
            sys.exit(f"{data}/inst/{file_of(i)} does not have the checksum in INSTANCES.sha256")
    bench.INST = work / "inst"
    if todo_exact:
        (work / "exact").mkdir(exist_ok=True)
        sums = dict(line.split()[::-1] for line in (HERE / "EXACT.sha256").read_text().splitlines())
        for r in todo_exact:
            copy = Path(shutil.copyfile(data / "exact" / r["file"], work / "exact" / r["file"]))
            if hashlib.sha256(copy.read_bytes()).hexdigest() != sums[r["file"]]:
                sys.exit(f"{data}/exact/{r['file']} does not have the checksum in EXACT.sha256")

    proto = {kind: build_prototype(commit, work) for kind, commit in PROTOTYPE.items()} if todo else {}
    if todo_asym:
        proto["mix"] = build_prototype(ASYM_PROTOTYPE, work)
    python, found = install(wheel, work)
    unavailable = found["unavailable"]
    if unavailable:
        print(f"Path modes not available in this version: {', '.join(unavailable)}", flush=True)

    cpu = next((line.split(":")[1].strip() for line in Path("/proc/cpuinfo").read_text().splitlines()
                if line.startswith("model name")), platform.machine())
    meta = dict(date=time.strftime("%Y-%m-%d %H:%M"), short=args.short, version=found["version"], wheel=wheel.name,
                sha256=hashlib.sha256(wheel.read_bytes()).hexdigest(), machine=f"{cpu}, Linux {platform.release()}",
                runner=call(["git", "-C", HERE, "describe", "--always", "--dirty"]).decode().strip(), busy=warnings)
    stem = work / "results" / (time.strftime("%Y%m%d-%H%M%S") + ("-short" if args.short else ""))
    ctx = dict(tmp=work / "tmp", linkern=linkern, proto=proto, python=python, locks=[f.fileno() for f in locks])
    runs, parts = [], []

    with open(f"{stem}.jsonl", "x") as log:
        def save(rec):
            log.write(json.dumps(rec) + "\n")
            log.flush()
            print(json.dumps(rec), flush=True)
            return rec

        def measure(todo_jobs):
            print(f"{len(todo_jobs)} runs, at least {sum(j[3] for j in todo_jobs) / 60:.0f} minutes", flush=True)
            for job in todo_jobs:
                runs.append(save(run(ctx, *job)))

        log.write(json.dumps(meta) + "\n")
        print(f"Runs are saved in {stem}.jsonl", flush=True)
        if todo:
            parts.append(run_coordinates(meta, todo, measure, runs, unavailable))
        if todo_bounds:
            print(f"{len(todo_bounds)} lower bounds, a few seconds each", flush=True)
            bounds = [save(run_bound(ctx, *cell)) for cell in todo_bounds]
            paths = [save(run(ctx, "new", name, mode, BOUND_PATH_BUDGET, 1)) for name, mode in todo_bounds if mode != "tour"]
            parts.append(report_bounds(meta, evaluate_bounds(todo_bounds, bounds, paths), bounds + paths))
            runs += bounds + paths
        if todo_asym:
            parts.append(run_asym(meta, todo_asym, measure, runs))
        if todo_exact:
            print(f"{len(todo_exact)} exact solves, then those for the goals", flush=True)
            meta["budget"], ctx["exact"] = args.budget or 1, work / "exact"  # the budget of the short mode

            def solve(row, budget, goal):
                runs.append(save(solve_one(ctx, row, budget, goal)))
                return runs[-1]

            parts.append(run_exact(meta, todo_exact, solve))
        if todo_cores:
            start = len(runs)
            # Thread counts alternate inside each seed, so slow drifts hit both.
            measure([("new", *cell, seed, threads) for seed in CORES_SEEDS for cell in todo_cores for threads in CORES_THREADS])
            parts.append(report_cores(meta, evaluate_cores(todo_cores, runs[start:]), runs[start:]))

    text, passed = "\n".join(text for text, _ in parts), all(passed for _, passed in parts)
    Path(f"{stem}.md").write_text(text)
    print("\n" + text + f"\nSaved as {stem}.md")
    if args.short:  # succeeds if every step ran and every run gave a valid tour or bound
        sys.exit(any("error" in r for r in runs))
    sys.exit(not passed)


if __name__ == "__main__":
    if sys.argv[1:2] == ["probe"]:
        probe()
    elif sys.argv[1:2] == ["child"]:
        child(*sys.argv[2:])
    elif sys.argv[1:2] == ["exact-child"]:
        exact_child(*sys.argv[2:])
    elif sys.argv[1:2] == ["bound-child"]:
        bound_child(*sys.argv[2:])
    else:
        main()
