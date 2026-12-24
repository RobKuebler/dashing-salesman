"""Measure rival TSP solvers at fixed wall-time budgets on one pinned core.

    work/venv/bin/python bench.py pilot|run     (run resumes: finished jobs are skipped)
    work/venv/bin/python bench.py report

Wall time is measured from outside: from instance ready (file or matrix) to tour returned.
Every tour is checked and rescored here. A solver is killed at twice its budget ("no tour").
"""
import json, os, statistics, subprocess, sys, threading, time
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent
WORK, INST, TMP = HERE / "work", HERE / "work/inst", HERE / "work/tmp"
LKH = WORK / "lkh/LKH-2.0.11/LKH"
LINKERN = WORK / "concorde/concorde/LINKERN/linkern"
PROTO = HERE.parent / "prototype-core-search/target/release/proto"  # ticket 07; build with cargo build --release
CORE = 2

# Optimal, or best known (LKH's tours) where marked *.
REF = {
    "pcb3038": 137694, "fnl4461": 182566, "xmc10150": 28387, "d18512": 645238,
    "E10k.0": 71865826, "C10k.0": 33001034,              # *
    "pla85900": 142382641, "E100k.0": 225784127, "C100k.0": 104617752,  # last two *
    "E31k.0": 127282138, "C31k.0": 59545390,             # *
    "ftv170": 2755, "rbg443": 2720, "rtilt1000.20": 29224170,
    "code253": 106957, "disk1000.20": 46662510, "shop1000.20": 1269796, "super1000.20": 5518,
}
SMALL = ["pcb3038", "fnl4461", "xmc10150", "E10k.0", "C10k.0", "d18512"]
MID = ["E31k.0", "C31k.0"]
LARGE = ["pla85900", "E100k.0", "C100k.0"]
ASYM = ["ftv170", "rbg443", "rtilt1000.20", "disk1000.20", "shop1000.20", "super1000.20"]


def load(name):
    """Return (coords, metric) or (matrix, 'ATSP')."""
    mat = INST / f"{name}.mat"
    if mat.exists():
        toks = mat.read_text().split()
        n = int(toks[0])
        m = np.array(toks[2:2 + n * n], dtype=np.int64).reshape(n, n)
        np.fill_diagonal(m, 0)
        return m, "ATSP"
    metric, rows, on = None, [], False
    for line in (INST / f"{name}.tsp").read_text().splitlines():
        if on:
            p = line.split()
            if len(p) < 3:
                break
            rows.append((float(p[1]), float(p[2])))
        elif line.startswith("EDGE_WEIGHT_TYPE"):
            metric = line.split(":")[1].strip()
        elif line.startswith("NODE_COORD_SECTION"):
            on = True
    assert metric in ("EUC_2D", "CEIL_2D"), metric
    return np.array(rows), metric


def rounded(d, metric):
    return (np.ceil(d) if metric == "CEIL_2D" else np.floor(d + 0.5)).astype(np.int64)


def score(data, metric, tour):
    t = np.asarray(tour, dtype=np.int64)
    n = len(data)
    if len(t) != n or not np.array_equal(np.sort(t), np.arange(n)):
        raise ValueError("not a valid tour")
    u = np.roll(t, -1)
    if metric == "ATSP":
        return int(data[t, u].sum())
    return int(rounded(np.hypot(*(data[t] - data[u]).T), metric).sum())


def full_matrix(data, metric, dtype):
    if metric == "ATSP":
        return data.astype(dtype)
    out = np.empty((len(data), len(data)), dtype=dtype)
    for i, p in enumerate(data):
        row = rounded(np.hypot(*(data - p).T), metric)
        assert row.max() <= np.iinfo(dtype).max, "distance too large"
        out[i] = row
    return out


def child(solver, name, budget, seed, out):
    """Runs in its own pinned process: only the solver call is timed."""
    begin = time.perf_counter()
    data, metric = load(name)
    if solver == "fast-tsp":
        import fast_tsp
        m = full_matrix(data, metric, np.uint16)
        t0 = time.perf_counter()
        tour = fast_tsp.find_tour(m, duration_seconds=budget, max_threads=1, seed=seed)
    else:
        from ortools.constraint_solver import pywrapcp, routing_enums_pb2 as e
        m = full_matrix(data, metric, np.int64).tolist()
        t0 = time.perf_counter()
        man = pywrapcp.RoutingIndexManager(len(m), 1, 0)
        r = pywrapcp.RoutingModel(man)
        r.SetArcCostEvaluatorOfAllVehicles(r.RegisterTransitMatrix(m))
        p = pywrapcp.DefaultRoutingSearchParameters()
        p.first_solution_strategy = e.FirstSolutionStrategy.PATH_CHEAPEST_ARC
        p.local_search_metaheuristic = e.LocalSearchMetaheuristic.GUIDED_LOCAL_SEARCH
        p.time_limit.FromMilliseconds(max(1, int(1000 * (budget - time.perf_counter() + t0))))
        s = r.SolveWithParameters(p)
        tour, i = [], r.Start(0)
        while s and not r.IsEnd(i):
            tour.append(man.IndexToNode(i))
            i = s.Value(r.NextVar(i))
    wall = time.perf_counter() - t0
    Path(out).write_text(json.dumps({"wall": wall, "prep": t0 - begin, "tour": [int(c) for c in tour]}))


def sample_mhz(stop, acc):
    f = Path(f"/sys/devices/system/cpu/cpu{CORE}/cpufreq/scaling_cur_freq")
    while not stop.wait(1):
        acc.append(int(f.read_text()) / 1000)


def run(solver, name, budget, seed):
    TMP.mkdir(exist_ok=True)
    out = TMP / "tour"
    out.unlink(missing_ok=True)
    data, metric = load(name)
    pin = ["taskset", "-c", str(CORE)]
    path, slack = INST / f"{name}.tsp", 0
    if solver == "linkern":
        cmd = [LINKERN, "-Q", "-s", seed, "-t", budget, "-R", 2_000_000_000, "-o", out, path]
    elif solver.startswith("lkh"):
        if metric == "ATSP":
            path = TMP / f"{name}.atsp"
            if not path.exists():
                rows = "\n".join(" ".join(map(str, r)) for r in data.tolist())
                path.write_text(f"NAME: x\nTYPE: ATSP\nDIMENSION: {len(data)}\nEDGE_WEIGHT_TYPE: EXPLICIT\n"
                                f"EDGE_WEIGHT_FORMAT: FULL_MATRIX\nEDGE_WEIGHT_SECTION\n{rows}\nEOF\n")
        par = (f"PROBLEM_FILE = {path}\nTOUR_FILE = {out}\nRUNS = 1\nSEED = {seed}\n"
               f"MAX_TRIALS = 1000000000\nTOTAL_TIME_LIMIT = {budget}\nTRACE_LEVEL = 0\n")
        if solver == "lkh-large":  # Taillard and Helsgaun's settings for large instances
            par += ("CANDIDATE_SET_TYPE = DELAUNAY PURE\nEXTRA_CANDIDATES = 4\n"
                    "INITIAL_TOUR_ALGORITHM = QUICK-BORUVKA\nSUBGRADIENT = NO\n")
        (TMP / "par").write_text(par)
        cmd = [LKH, TMP / "par"]
    elif solver == "proto":
        path = INST / f"{name}.mat" if metric == "ATSP" else path
        cmd = ["prlimit", "--as=1500000000", PROTO, path, "--budget", budget, "--seed", seed, "--out", out,
               "--cand", 8, "--quad", 2, "--breadth", "8,8" if metric == "ATSP" else "8,8,3",
               "--kick", "walk", "--steps", 15, "--temp", 0.3]
    elif solver in ("proto-price", "proto-merge", "proto-route", "proto-array"):  # ticket 13: prices and candidates from spanning trees
        # More time per city: hotter start. proto-merge: five cooler runs, combined by partition crossover.
        temp = 0.1 if solver == "proto-merge" else min(1, max(0.1, 0.1 * budget * 1000 / len(data)))
        cmd = ["prlimit", "--as=1500000000", PROTO, path, "--budget", budget, "--seed", seed, "--out", out,
               "--cand", 8, "--quad", 2, "--breadth", "8,8,3", "--kick", "walk", "--steps", 10, "--temp", temp, "--aim", 8, "--runs", 5 if solver == "proto-merge" else 1,
               "--ascent", 100, "--step", 1, "--decay", 0.01]
        if solver in ("proto-route", "proto-array"):  # ticket 15: kicks that reconnect long edges
            cmd += ["--hop", 0.6, "--repair", 0]
    elif solver in ("proto-dir", "proto-skew", "proto-auto"):  # ticket 14: original matrix; auto picks one of the two
        flags = {"auto": "--mode auto", "dir": "--mode dir --price 2 --alpha 5 --breadth 5,5,3,3 --kick seg3 --window 50 --temp 0.1 --ascent 300",
                 "skew": "--mode skew --price 0 --breadth 8,8,3 --kick walk --steps 10 --temp 0.3"}[solver[6:]]
        cmd = ["prlimit", "--as=1500000000", PROTO, INST / f"{name}.mat", "--budget", budget, "--seed", seed, "--out", out, "--cand", 8, *flags.split()]
    else:
        cmd = [sys.executable, __file__, "child", solver, name, budget, seed, out]
        slack = 60  # untimed imports and matrix building
    stop, mhz = threading.Event(), []
    th = threading.Thread(target=sample_mhz, args=(stop, mhz))
    th.start()
    t0 = time.perf_counter()
    rec = dict(solver=solver, instance=name, budget=budget, seed=seed)
    try:
        p = subprocess.run([*pin, *map(str, cmd)], cwd=TMP, stdin=subprocess.DEVNULL,
                           capture_output=True, text=True, timeout=2 * budget + slack)
        rec["wall"] = time.perf_counter() - t0
        if not out.exists():
            rec["error"] = f"no tour; exit {p.returncode}: {(p.stdout + p.stderr)[-300:]}"
        elif solver == "linkern":
            lines = out.read_text().splitlines()[1:]
            tour = [int(x.split()[0]) for x in lines]
            own, ours = sum(int(x.split()[2]) for x in lines), score(data, metric, tour)
            if own != ours:
                raise ValueError(f"linkern says {own}, scorer says {ours}")
        elif solver.startswith("proto"):
            tour = [int(x) for x in out.read_text().split()]
        elif solver.startswith("lkh"):
            toks = out.read_text().split("TOUR_SECTION")[1].split()
            tour = [int(x) - 1 for x in toks[:toks.index("-1")]]
        else:
            j = json.loads(out.read_text())
            rec["wall"], rec["prep"], tour = j["wall"], j["prep"], j["tour"]
        if "error" not in rec:
            rec["cost"] = score(data, metric, tour)
            rec["excess_pct"] = 100 * (rec["cost"] / REF[name] - 1)
    except subprocess.TimeoutExpired:
        rec["wall"], rec["error"] = time.perf_counter() - t0, "no tour by twice the budget"
    except Exception as e:  # an unattended run must go on
        rec["error"] = repr(e)
    finally:
        stop.set()
        th.join()
    rec["mhz"] = round(statistics.mean(mhz)) if mhz else None
    rec["load1"] = os.getloadavg()[0]
    return rec


def jobs():
    """Solvers alternate inside each seed, so slow drifts of the laptop hit all of them."""
    for seed in (1, 2, 3):
        for b in (1, 10, 60):
            for i in SMALL:
                for s in ("lkh", "lkh-large", "linkern", "fast-tsp"):
                    if s == "lkh" and b == 1:
                        continue
                    if s != "fast-tsp" or i not in ("E10k.0", "C10k.0"):  # over 65,535
                        yield s, i, b, seed
                if seed == 1 and b > 1 and i in ("pcb3038", "fnl4461"):
                    yield "ortools", i, b, seed
        for i in ASYM:
            yield "lkh", i, 10, seed
            if seed == 1:  # OR-Tools is deterministic
                yield "ortools", i, 10, seed
        for i in LARGE:
            for s in ("lkh-large", "linkern"):
                for b in (10, 60):
                    yield s, i, b, seed
    for i in LARGE:
        for s in ("lkh-large", "linkern"):
            yield s, i, 300, 1
    yield "lkh", "E100k.0", 300, 1
    # Ticket 07's prototype, run later than the rivals on the same machine and core.
    for seed in (1, 2, 3):
        for i, b in [(i, b) for i in SMALL for b in (1, 10, 60)] + [(i, 10) for i in ASYM] + [(i, b) for i in LARGE for b in (10, 60)]:
            yield "proto", i, b, seed
    for i in LARGE:
        yield "proto", i, 300, 1
    # Ticket 13, coordinates only, no 300 s runs.
    for seed in (1, 2, 3):
        for i, b in [(i, b) for i in SMALL for b in (1, 10, 60)] + [(i, b) for i in LARGE for b in (10, 60) if seed < 3]:
            yield "proto-price", i, b, seed
        for i in ("xmc10150", "E10k.0", "C10k.0"):
            if seed < 3:
                yield "proto-merge", i, 60, seed
    # Ticket 15, same instances as ticket 13.
    for seed in (1, 2, 3):
        for i, b in [(i, b) for i in SMALL for b in (1, 10, 60)] + [(i, b) for i in LARGE for b in (10, 60) if seed < 3]:
            yield "proto-route", i, b, seed
    # Ticket 11: same settings as proto-route, with the faster array from ticket 09. Large instances first.
    for seed in (1, 2):
        for i, b in [(i, b) for i in LARGE for b in (10, 60)]:
            yield "proto-array", i, b, seed
    for seed in (1, 2, 3):
        for i, b in [(i, b) for i in SMALL for b in (1, 10, 60)]:
            yield "proto-array", i, b, seed
    # Ticket 11: fills the gap between 18,512 and 85,900 cities.
    for seed in (1, 2):
        for i in MID:
            for s in ("proto-array", "linkern", "lkh-large"):
                for b in (10, 60):
                    yield s, i, b, seed
    # Ticket 14: asymmetric instances without conversion.
    for seed in (1, 2, 3):
        for i, b in [(i, b) for b in (1, 10) for i in ASYM]:
            yield "proto-auto", i, b, seed
    for i in ("rtilt1000.20", "disk1000.20", "shop1000.20", "super1000.20"):
        for s in ("proto-dir", "proto-skew"):
            yield s, i, 10, 1


def pilot():
    # The scorer must reject broken tours and reproduce a hand-computed cost.
    sq = np.array([(0, 0), (0, 1), (1, 1), (1, 0)], float)
    assert score(sq, "EUC_2D", [0, 1, 2, 3]) == 4
    assert score(sq, "EUC_2D", [0, 2, 1, 3]) == 4 and score(sq, "CEIL_2D", [0, 2, 1, 3]) == 6
    assert score(np.array([[0, 1, 9], [9, 0, 1], [1, 9, 0]]), "ATSP", [0, 1, 2]) == 3
    for bad in ([0, 1, 2], [0, 1, 2, 2]):
        try:
            score(sq, "EUC_2D", bad)
        except ValueError:
            continue
        raise AssertionError(bad)
    for s, i, b in [("lkh", "pcb3038", 3), ("lkh-large", "pcb3038", 3), ("linkern", "pcb3038", 3),
                    ("fast-tsp", "pcb3038", 3), ("ortools", "pcb3038", 3), ("lkh", "rtilt1000.20", 4),
                    ("lkh", "ftv170", 2), ("ortools", "ftv170", 2), ("linkern", "pla85900", 5),
                    ("lkh-large", "pla85900", 5)]:
        print(json.dumps(run(s, i, b, 1)), flush=True)


def report(path):
    groups = {}
    for r in map(json.loads, path.read_text().splitlines()):
        groups.setdefault((r["instance"], r["budget"], r["solver"]), []).append(r)
    order = SMALL + MID + LARGE + ASYM
    print("| Instance | Budget | Solver | Excess %, median (min to max) | Wall s, max | Runs |\n|---|---|---|---|---|---|")
    for (i, b, s), rs in sorted(groups.items(), key=lambda k: (order.index(k[0][0]), k[0][1], k[0][2])):
        ok = [r["excess_pct"] for r in rs if "cost" in r]
        q = f"{statistics.median(ok):.2f} ({min(ok):.2f} to {max(ok):.2f})" if ok else "no tour"
        runs = f"{len(ok)}/{len(rs)}" if len(ok) < len(rs) else len(rs)
        print(f"| {i} | {b} s | {s} | {q} | {max(r['wall'] for r in rs):.1f} | {runs} |")


if __name__ == "__main__":
    mode, results = sys.argv[1], HERE / "results.jsonl"
    if mode == "child":
        s, i, b, seed, out = sys.argv[2:]
        child(s, i, float(b), int(seed), out)
    elif mode == "pilot":
        pilot()
    elif mode == "report":
        report(results)
    elif mode == "run":
        key = lambda r: (r["solver"], r["instance"], r["budget"], r["seed"])
        done = {key(json.loads(x)) for x in results.read_text().splitlines()} if results.exists() else set()
        todo = [j for j in jobs() if j not in done]
        print(len(todo), "jobs, at least", sum(j[2] for j in todo) // 60, "minutes", flush=True)
        for j in todo:
            rec = run(*j)
            with results.open("a") as f:
                f.write(json.dumps(rec) + "\n")
            print(json.dumps(rec), flush=True)
