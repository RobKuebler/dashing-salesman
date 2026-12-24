"""Every open measurement of version one in one night, strictly one after the other.

    python3 night.py prepare              by day: builds everything and tries every step in miniature
    python3 night.py start                in the evening: checks the machine, then runs in the background
    python3 night.py start --only NAME …  only these steps

"start" runs as a systemd service, so the terminal and all other programs may be closed. Only logging out, shutting
down or `systemctl --user stop dashing-salesman-night` ends it. Each step is a service of its own with a memory limit
and a time limit. A program over the memory limit dies alone, the step and the night go on, and the summary says so.
Results are in night-work/latest/: summary.md and one log per step. Needs setup.sh. Nothing uses the network.
"""
import argparse, fcntl, os, re, shutil, subprocess, sys, time
from dataclasses import dataclass
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / "night-work"
UNIT = "dashing-salesman-night"
LOCK = "/tmp/dashing-salesman-bench.lock"  # the gate's and the quick benchmark's
BENCH_LOCKS = [Path(LOCK), HERE / "work/bench.lock"]  # the second one is the older scripts'
BUILD_LOCKS = [Path.home() / f".cache/dashing-salesman-build{i}.lock" for i in ("", "-2", "-3")]

# The version under test is main with ticket 27. The others are the versions just before a ticket.
WHEELS = {"new": "97bdad5", "before27": "45719ec", "before22": "a84b867", "before15": "6249d8f"}
CLUSTERED = Path.home() / ".config/Claude/side-session-notes/local_1690ef88-f535-4af9-a682-aa928e49bad3/clustered-time.py"


@dataclass
class Step:
    name: str
    tickets: str
    command: str
    trial: str  # the same in miniature
    minutes: float = 0  # stopped after this time; 0 is no limit
    memory_gb: float = 3
    own_lock: bool = False  # takes the benchmark lock itself


def per_version(old, command):
    return f"for v in {old} new; do {command}; done"


def gate(part, tickets, minutes):
    command = f"$N/env/new/bin/python gate.py --wheel $N/wheel/new/*.whl --part {part}"
    return Step(f"gate-{part}", tickets, command, command + " --short", minutes, own_lock=True)


SERVICE = "taskset -c 2 $N/env/$v/bin/python $N/src/new/.scratch/tsp-solver/bench/service_times.py run"
REPORT = "; $N/env/new/bin/python $N/src/new/.scratch/tsp-solver/bench/service_times.py report"
MATRIX = "$N/env/new/bin/python matrix_time_and_memory.py"
EXACT = "$N/env/new/bin/python exact_time_and_memory.py"
BIG = "work/inst/E10k.0.tsp work/inst/C10k.0.tsp"
HUNDRED = "work/exact/{kroA100,kroB100,rd100,E100.3,C100.3}.tsp work/exact/M100.3.mat"
KICKS = "./time_per_kick.sh 86d40e7 $NEW $N/time-per-kick-$NEW work/tune/{E10000.11,E10000.12,C10000.11}.tsp"
QUICK = "python3 quick_benchmark.py --work $N/quick $NEW"

STEPS = [
    Step("service-times-kinds", "27",
         per_version("before27", f"{SERVICE} $OUT/kinds.jsonl $v --budget 0.2 --service 100000 work/t20/{{small,mid}}/*.mat")
         + f"{REPORT} $OUT/kinds.jsonl",
         per_version("before27", f"{SERVICE} $OUT/kinds.jsonl $v --budget 0.01 --seeds 1 work/t20/small/*1.mat")
         + f"{REPORT} $OUT/kinds.jsonl", 60),
    Step("service-times-c3000", "27",
         per_version("before27", f"for s in 1 10; do {SERVICE} $OUT/c3000.jsonl $v --budget $s --seeds 5 work/tune/C3000.11.tsp; done")
         + f"{REPORT} $OUT/c3000.jsonl",
         per_version("before27", f"{SERVICE} $OUT/c3000.jsonl $v --budget 0.1 --seeds 1 work/tune/C3000.11.tsp")
         + f"{REPORT} $OUT/c3000.jsonl", 30),
    Step("matrix-lower-bound", "16", f"{MATRIX} {BIG}", f"{MATRIX} --cities 3000 {BIG}", 40, 5),
    Step("matrix-solve", "18", f"{MATRIX} --solve 10 {BIG}", f"{MATRIX} --cities 3000 --solve 1 {BIG}", 40, 5),
    Step("exact-without-budget", "21", f"{EXACT} --budget 0 {BIG}", f"{EXACT} --budget 1 {HUNDRED}", 20),
    Step("exact-many-parts", "21", f"{EXACT} --budget 60 work/exact/{{pr76,kroA200,C200.4}}.tsp",
         f"{EXACT} --budget 1 work/exact/{{pr76,kroA200,C200.4}}.tsp", 15),
    Step("bound-of-clusters", "15", per_version("before15", f'echo "== $v"; taskset -c 2 $N/env/$v/bin/python {CLUSTERED}'),
         per_version("before15", f"sed 's/3_000, 10_000, 100_000/300/' {CLUSTERED} | $N/env/$v/bin/python -"), 40),
    Step("time-per-kick", "17", KICKS, f"KICKS=1000 {KICKS}", 60),
    Step("exact-before-and-after", "22",
         "for round in 1 2 3; do " + per_version("before22", f'echo "== $round $v"; $N/env/$v/bin/python exact_time_and_memory.py {HUNDRED}') + "; done",
         per_version("before22", f"$N/env/$v/bin/python exact_time_and_memory.py --budget 1 {HUNDRED}"), 30),
    Step("quick-with-itself", "24", f"{QUICK} $NEW", f"{QUICK} $NEW --tiny", 45, own_lock=True),
    Step("quick-with-slowed", "24", f"{QUICK} $(cat $N/slowed)", f"{QUICK} $(cat $N/slowed) --tiny", 45, own_lock=True),
    gate("asymmetric", "20", 180),
    gate("exact", "23, 21", 150),
    gate("several-cores", "14", 40),
    gate("lower-bound", "26", 20),
    gate("coordinates", "12", 0),  # last, because it takes longest
]


def run_all(steps, execute, enough):
    """Runs the steps in order. One without enough free memory gets a second chance after all others."""
    outcomes, waiting = {}, []
    for step in steps:
        if enough(step):
            outcomes[step.name] = execute(step)
        else:
            waiting.append(step)
    for step in waiting:
        outcomes[step.name] = execute(step) if enough(step) else "SKIPPED, not enough free memory"
    return outcomes


def execute(step, command, folder, env):
    """Runs the command in a service of its own and says how it ended. The log also gets its peak memory."""
    log = Path(folder) / f"{step.name}.log"
    group = "/sys/fs/cgroup$(cut -d: -f3 /proc/self/cgroup)"
    script = f"""set -o pipefail
        report() {{ echo "PEAK MEMORY $(($(cat {group}/memory.peak) / 1000000)) MB, KILLED FOR MEMORY $(sed -n 's/^oom_kill //p' {group}/memory.events)"; }}
        trap report EXIT
        trap 'failed=1' ERR  # what comes after a failure still runs
        {command}
        exit ${{failed:-0}}"""
    limits = [f"MemoryMax={int(step.memory_gb * 2**30)}", "MemorySwapMax=0", "OOMPolicy=continue",
              "ManagedOOMPreference=omit", f"PartOf={UNIT}.service"]
    if step.minutes:
        limits.append(f"RuntimeMaxSec={step.minutes * 60}")
    variables = {**env, "PATH": os.environ["PATH"], "UV_OFFLINE": "1", "CARGO_NET_OFFLINE": "true", "CARGO_BUILD_JOBS": "1"}
    with open(log, "w") as out:
        code = subprocess.run(
            ["systemd-run", "--user", "--wait", "--pipe", "--collect", f"--working-directory={HERE}",
             *(f"--property={limit}" for limit in limits), *(f"--setenv={k}={v}" for k, v in variables.items()),
             *([] if step.own_lock else ["flock", "-n", LOCK]), "bash", "-c", script.replace("$", "$$")],
            stdin=subprocess.DEVNULL, stdout=out, stderr=out).returncode
    text = log.read_text(errors="replace")
    if "Finished with result: timeout" in text:
        return f"STOPPED after {step.minutes} minutes"
    outcome = f"exit code {code}" if code else "done"
    if code == 1 and "Saved as " in text:  # the gate's last words, whether it passed or not
        outcome = "finished, a rule is NOT MET"
    killed = re.search(r"KILLED FOR MEMORY (\d+)", text)
    return outcome + (", BUT a program ran out of memory" if killed and int(killed[1]) else "")


def hold(locks):
    """The open lock files, or None if someone else holds one. They are held until they are closed."""
    held = [open(path, "a") for path in locks]
    try:
        for file in held:
            fcntl.flock(file, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return None
    return held


def free_gb():
    return int(re.search(r"MemAvailable: +(\d+)", Path("/proc/meminfo").read_text())[1]) / 1e6


def enough(step):
    """Waits up to ten minutes for the step's memory and 1 GB for everything else."""
    for _ in range(60):
        if free_gb() >= step.memory_gb + 1:
            return True
        time.sleep(10)
    return False


def problems(on_mains, free_gb, disk_gb, busy, missing):
    found = [] if on_mains else ["The charger is not connected."]
    needed = max(step.memory_gb for step in STEPS) + 2
    if free_gb < needed:
        found.append(f"Only {free_gb:.1f} GB of memory are free, {needed:.0f} are needed. Restart the computer and open nothing else.")
    if disk_gb < 10:
        found.append(f"Only {disk_gb:.0f} GB of disk space are free.")
    if busy:
        found.append("These programs would falsify the results: " + ", ".join(busy))
    if missing:
        found.append("Missing, run setup.sh and `night.py prepare`: " + ", ".join(missing))
    return found


def machine():
    """What problems() wants to know."""
    supplies = [p for p in Path("/sys/class/power_supply").iterdir() if (p / "online").exists()]
    top = subprocess.run(["top", "-b", "-n2", "-d5", "-w200"], capture_output=True, text=True).stdout
    rows = [line.split() for line in top.split("PID USER")[-1].splitlines()[1:] if line.strip()]
    data = ["inst/E100k.0.tsp", "inst/code253.mat", "exact/pr152.tsp", "tune/C3000.11.tsp", "t20/small", "t20/mid",
            "concorde/concorde/LINKERN/linkern"]
    needed = [HERE / "work" / file for file in data] + [CLUSTERED, WORK / "slowed", WORK / f"tried-{WHEELS['new']}"]
    needed += [WORK / "env" / name / commit for name, commit in WHEELS.items()]
    others = [what for what, locks in [("a build", BUILD_LOCKS), ("another benchmark", BENCH_LOCKS)] if not hold(locks)]
    return dict(on_mains=not supplies or any((p / "online").read_text().strip() == "1" for p in supplies),
                free_gb=free_gb(), disk_gb=shutil.disk_usage(HERE).free / 1e9,
                busy=others + [f"{row[11]} ({float(row[8].replace(',', '.')):.0f}% of a core)" for row in rows
                               if float(row[8].replace(",", ".")) > 20 and row[11] != "top"],
                missing=[str(p) for p in needed if not p.exists()])


def call(*cmd, **kw):
    return subprocess.run([str(c) for c in cmd], check=True, **kw)


def build(name, commit):
    """The wheel of a commit and an environment with it, both in WORK."""
    src, wheel, env = WORK / "src" / name, WORK / "wheel" / name, WORK / "env" / name
    if (env / commit).exists():
        return
    for folder in (src, wheel, env):
        shutil.rmtree(folder, ignore_errors=True)
    src.mkdir(parents=True)
    tar = call("git", "-C", ROOT, "archive", commit, stdout=subprocess.PIPE).stdout
    call("tar", "-x", "-C", src, input=tar)
    call("systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0", "nice", "-n19", "uvx",
         "--from", "maturin>=1.16,<2", "maturin", "build", "--release", "--locked", "--out", wheel,
         cwd=src, env={**os.environ, "CARGO_BUILD_JOBS": "1"})
    call("uv", "venv", "-q", "--python", "3.14", env)
    # All versions are called 0.0.0, so nothing may come from uv's cache.
    call("uv", "pip", "install", "-q", "--reinstall-package", "dashing-salesman", "--no-cache", "-p", env / "bin/python",
         "numpy", next(wheel.glob("*.whl")))
    (env / commit).touch()


def slowed():
    """A commit on no branch: the new version with an empty loop after every local kick (ticket 24)."""
    tree = WORK / "slowed-tree"
    call("git", "-C", ROOT, "worktree", "add", "-q", "--detach", tree, WHEELS["new"])
    try:
        file = tree / "dashing-salesman/src/search.rs"
        kick = "\n            self.kick(random);\n"
        text = file.read_text()
        assert text.count(kick) == 1, "the kick is no longer where ticket 24 found it"
        file.write_text(text.replace(kick, kick + "            for i in 0..500_000u32 { std::hint::black_box(i); }\n"))
        commit = call("git", "-C", tree, "stash", "create", stdout=subprocess.PIPE, text=True).stdout.strip()
    finally:
        call("git", "-C", ROOT, "worktree", "remove", "--force", tree)
    (WORK / "slowed").write_text(commit)


def run(steps, trial):
    """Runs the steps with a summary that is up to date after each. Returns whether all of them finished."""
    out = WORK / (time.strftime("%Y%m%d-%H%M%S") + ("-trial" if trial else ""))
    out.mkdir(parents=True)
    latest = WORK / ("latest-trial" if trial else "latest")
    latest.unlink(missing_ok=True)
    latest.symlink_to(out.name)
    env = {"N": str(WORK), "OUT": str(out), "NEW": WHEELS["new"]}
    lines = [f"# {'Trial' if trial else 'Night run'} of {WHEELS['new']}", "", "| Step | Ticket | Ended | Minutes | Peak memory | Result |",
             "|---|---|---|---|---|---|"]
    summary = out / "summary.md"

    def one(step):
        summary.write_text("\n".join([*lines, "", f"Running: {step.name}, since {time.strftime('%H:%M')}", ""]))
        began = time.monotonic()
        outcome = execute(step, step.trial if trial else step.command, out, env)
        peak = re.search(r"PEAK MEMORY (\d+ MB)", (out / f"{step.name}.log").read_text(errors="replace"))
        lines.append(f"| {step.name} | {step.tickets} | {time.strftime('%H:%M')} | {(time.monotonic() - began) / 60:.1f} "
                     f"| {peak[1] if peak else '?'} | {outcome} |")
        print(lines[-1], flush=True)
        return outcome

    outcomes = run_all(steps, one, enough)
    skipped = [f"{name}: {outcome}" for name, outcome in outcomes.items() if outcome.startswith("SKIPPED")]
    summary.write_text("\n".join([*lines, "", *skipped, "", "Finished. What was measured is in the logs. \"done\" only says that nothing went wrong.", ""]))
    return all(outcome == "done" for outcome in outcomes.values())


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("action", choices=["prepare", "start", "inside"], help="inside: what the service of start runs")
    ap.add_argument("--only", nargs="+", choices=[step.name for step in STEPS], metavar="NAME")
    ap.add_argument("--anyway", action="store_true", help="start despite problems")
    args = ap.parse_args()
    steps = [step for step in STEPS if not args.only or step.name in args.only]
    if args.action != "start":
        held = hold(BUILD_LOCKS)  # until this program ends, so that no session builds meanwhile
        if not held:
            sys.exit("NOT STARTED: another session is building.")
    if args.action == "inside":
        sys.exit(not run(steps, trial=False))
    if args.action == "prepare":
        tried = WORK / f"tried-{WHEELS['new']}"
        tried.unlink(missing_ok=True)
        for name, commit in WHEELS.items():
            build(name, commit)
        slowed()
        if not run(steps, trial=True):
            sys.exit(f"A step failed, see {WORK}/latest-trial/")
        if not args.only:
            tried.touch()
        return
    print("Checking the machine ...", flush=True)
    found = problems(**machine())
    if found and not args.anyway:
        sys.exit("NOT STARTED:\n- " + "\n- ".join(found))
    only = ["--only", *args.only] if args.only else []
    call("systemd-run", "--user", f"--unit={UNIT}", "--collect", "-q", "-p", "ManagedOOMPreference=omit",
         f"--working-directory={HERE}", f"--setenv=PATH={os.environ['PATH']}",
         "systemd-inhibit", "--what=sleep:idle", f"--who={UNIT}", "--why=Benchmarks",
         sys.executable, __file__, "inside", *only)
    time.sleep(3)
    if subprocess.run(["systemctl", "--user", "is-active", "-q", UNIT]).returncode:
        sys.exit(f"NOT STARTED, it ended at once. See: journalctl --user -u {UNIT}")
    print(f"Started. You can close everything, but don't log out.\nProgress: {WORK}/latest/summary.md\nStop: systemctl --user stop {UNIT}")


if __name__ == "__main__":
    main()
