"""The quick benchmark (section 11 of the spec): the speed and peak memory of two commits side by side, in about
5 minutes. It warns from 10% slower per kick, or per run where there are no kicks. A slowdown never makes it fail.

    python quick_benchmark.py BEFORE AFTER [--work DIR] [--data DIR] [--exact FILE]

BEFORE and AFTER are two commits, for example the last release and HEAD. --data holds what setup.sh made
(inst/E10k.0.tsp, C10k.0.tsp, E100k.0.tsp; exact/pr152.tsp); nothing is written there. --work gets both builds. Each
run has its own process on one core (CORE, default 2), and the two versions take turns, three times. The kicks are
fixed, without making that mode public: quick_benchmark.rs is added to the tests of both versions. It refuses to start
while the gate or another quick benchmark runs. Nothing else may run at the same time. Linux only.
--tiny --debug only tries the script.
"""
import argparse, fcntl, json, math, os, shutil, subprocess, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LOCK = Path("/tmp/dashing-salesman-bench.lock")  # the gate's, see gate.py; not imported, because that needs NumPy
ROUNDS = 3
VERSIONS = ("before", "after")
# name: (kind, file, cities, kicks). About 5 to 8 seconds per run, estimated from earlier measurements.
CASES = {
    "uniform cities": ("coordinates", "inst/E10k.0.tsp", 10_000, 100_000),
    "clustered cities": ("coordinates", "inst/C10k.0.tsp", 10_000, 15_000),
    "symmetric matrix": ("symmetric", "inst/E10k.0.tsp", 2_500, 100_000),
    "asymmetric matrix": ("asymmetric", "inst/E10k.0.tsp", 1_000, 100_000),
    "lower bound": ("lower_bound", "inst/E100k.0.tsp", 100_000, 0),
    "exact solve": ("exact", "exact/pr152.tsp", 152, 2_000),
}


def lock(path, mode="a"):
    """Holds the file until the process ends, however it ends."""
    f = open(path, mode)
    try:
        fcntl.flock(f, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        sys.exit(f"Another benchmark is running (lock {path}). Not starting.")
    return f


def compare(runs):
    """runs maps (case, version) to its (value, setup, peak MB, answer) of each round. Returns the lines to print and
    the warnings."""
    lines, warnings = [], []
    for case in dict.fromkeys(case for case, _ in runs):
        before, after = (runs[case, v] for v in VERSIONS)
        per_kick = CASES[case][0] not in ("lower_bound", "exact")
        unit = "µs per kick" if per_kick else "s"
        a, b = (min(r[0] for r in side) for side in (before, after))
        peaks = [max(r[2] for r in side) for side in (before, after)]
        same = len({r[3] for r in before + after}) == 1
        line = f"{case:18} {a:9.3f} {b:9.3f} {unit:11} {100 * (b / a - 1):+6.1f}%   peak {peaks[0]} / {peaks[1]} MB"
        if per_kick:
            line += f"   setup {min(r[1] for r in before):.2f} / {min(r[1] for r in after):.2f} s"
        lines.append(line + ("" if same else "   (different results)"))
        if a <= 0 or b <= 0:
            warnings.append(f"{case}: too fast to measure")
        elif math.inf in (a, b):
            warnings.append(f"{case} did not finish")
        elif b >= 1.1 * a * (1 - 1e-9):  # exactly 10% counts, despite rounding
            warnings.append(f"{case} is {100 * (b / a - 1):.1f}% slower")
    return lines, warnings


def call(cmd, **kw):
    p = subprocess.run([str(c) for c in cmd], stdout=subprocess.PIPE, **kw)
    if p.returncode:
        sys.exit(f"FAILED: {' '.join(map(str, cmd))}\n{p.stdout.decode(errors='replace')[-3000:]}")
    return p.stdout


def build(commit, src, target, profile):
    """The library's test program of that commit with the benchmark added."""
    shutil.rmtree(src, ignore_errors=True)
    src.mkdir(parents=True)
    root = call(["git", "-C", HERE, "rev-parse", "--show-toplevel"]).decode().strip()
    call(["tar", "-x", "-C", src], input=call(["git", "-C", root, "archive", commit]))
    tests = src / "dashing-salesman/src/tests"
    shutil.copy(HERE / "quick_benchmark.rs", tests)
    with open(tests / "mod.rs", "a") as f:
        f.write("mod quick_benchmark;\n")
    # git archive gives every file the commit's time, which is older than what cargo built from another commit.
    for f in src.rglob("*.rs"):
        f.touch()
    out = call(["cargo", "test", *profile, "--locked", "-p", "dashing-salesman", "--lib", "--no-run",
                "--message-format=json-render-diagnostics"], cwd=src, env={**os.environ, "CARGO_TARGET_DIR": str(target)})
    found = [m["executable"] for m in map(json.loads, out.splitlines()) if m.get("executable")]
    return found[-1]


def measure(program, kind, file, cities, kicks, held):
    env = {**os.environ, "CASE": kind, "FILE": str(file), "CITIES": str(cities), "KICKS": str(kicks)}
    # The run inherits the locks: should this script be killed, no benchmark starts while the run still goes on.
    out = call(["taskset", "-c", os.environ.get("CORE", "2"), program, "--ignored", "--exact",
                "tests::quick_benchmark::quick_benchmark", "--nocapture"], env=env, pass_fds=[f.fileno() for f in held]).decode()
    if "RESULT " not in out:
        sys.exit(f"FAILED: no result\n{out[-3000:]}")
    value, setup, peak, answer = out.split("RESULT ", 1)[1].split()[:4]
    return float(value), float(setup), int(peak), answer


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("before")
    ap.add_argument("after")
    ap.add_argument("--work", type=Path, default=Path.home() / ".cache/dashing-salesman-quick")
    ap.add_argument("--data", type=Path, help="default: bench/work of the main checkout")
    ap.add_argument("--exact", type=Path, help="another instance for the exact solve")
    ap.add_argument("--tiny", action="store_true", help="60 cities and 100 kicks, to try the script")
    ap.add_argument("--debug", action="store_true", help="debug builds, to try the script")
    args = ap.parse_args()
    held = [lock(LOCK)]
    if not args.data:
        git = call(["git", "-C", HERE, "rev-parse", "--path-format=absolute", "--git-common-dir"]).decode().strip()
        args.data = Path(git).parent / ".scratch/tsp-solver/bench/work"
    if (args.data / "bench.lock").exists():  # the older scripts' lock, as in gate.py; nothing is written
        held.append(lock(args.data / "bench.lock", "r"))
    files = {case: (args.data / file).resolve() for case, (_, file, _, _) in CASES.items()}
    if args.exact:
        files["exact solve"] = args.exact.resolve()
    elif not files["exact solve"].is_file():  # where ticket 16 of version one left it
        files["exact solve"] = (args.data / "t16/inst/pr152.tsp").resolve()
    if missing := sorted({str(f) for f in files.values() if not f.is_file()}):
        sys.exit(f"Missing, see setup.sh: {', '.join(missing)}")

    work = args.work.resolve()
    programs = {}
    for v in VERSIONS:
        commit = getattr(args, v)
        print(f"Building {v} ({commit}) ...", flush=True)
        programs[v] = build(commit, work / v, work / f"target-{v}", [] if args.debug else ["--release"])
    runs = {}
    for round_ in range(1, ROUNDS + 1):
        for case, (kind, _, cities, kicks) in CASES.items():
            if args.tiny:
                cities, kicks = 20 if kind == "exact" else 60, 100
            for v in VERSIONS:
                result = measure(programs[v], kind, files[case], cities, kicks, held)
                runs.setdefault((case, v), []).append(result)
                print(f"round {round_}, {case}, {v}: {result[0]:.3f}", flush=True)
    lines, warnings = compare(runs)
    print(f"\n{'case':18} {'before':>9} {'after':>9}", *lines, sep="\n")
    print(*(f"WARNING: {w}" for w in warnings) if warnings else ["No warning."], sep="\n")


if __name__ == "__main__":
    main()
