"""Ticket 20: solve against GA-EAX on the public instances, both on four cores. About 3 hours.

usage: PYTHON eax_compare.py prepare | run RESULTS.jsonl | report RESULTS.jsonl   (run goes on after a stop)

PYTHON needs numpy. prepare builds lib-run from this tree and GA-EAX from work/ga-eax/, both into work/.
GA-EAX has one thread, so four copies with different seeds run at once and the best tour counts. It runs once up to the
longest time and its best tour is read at every time limit on the way; its clock includes reading and preprocessing.
solve runs once per time limit. Without a tour in time, the result is "no tour". One seed. Each setting (population/offspring) is measured, and the report takes the best one for
each instance and time, which is in GA-EAX's favour.
"""
import fcntl
import json
import os
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path

import crossing
from crossing import bench

HERE = Path(__file__).resolve().parent
SOURCE = crossing.WORK / "ga-eax/GA-EAX-main/GA_EAX_1.0"
BUILT = crossing.WORK / "ga-eax-anytime"
SMALL = ["pcb3038", "fnl4461", "xmc10150", "E10k.0", "C10k.0", "d18512"]
LARGE = ["pla85900", "E100k.0", "C100k.0"]  # GA-EAX needs minutes here before its first tour
TIMES, LARGE_TIMES = [1, 10, 60, 300], [10, 60, 300]
SETTINGS = [(10, 10), (30, 10), (100, 30), (300, 30)]  # recommended: 300 and 30
NAMES = [f"eax {population}/{kids}" for population, kids in SETTINGS]
TINY_TIMES = TIMES[:3]  # 10/10 is only there for short times
# On the large instances only 30/10: until the first 30 tours are done, every setting gives the same tours.
BEST = bench.REF | crossing.OPTIMA
COPY_LIMIT = 3 * 2**30
LIMIT = ["systemd-run", "--user", "--scope", "-q", "-p", "MemoryMax=3G", "-p", "MemorySwapMax=0"]

# Our own lines, put into a copy of GA-EAX: it writes every new best tour at once (it only did at the end of a run).
KEEP = """#include <limits.h>
static void Keep( TEvaluator* eval, TIndi& indi )
{
  static int best = INT_MAX;
  if( indi.fEvaluationValue >= best ) return;
  best = indi.fEvaluationValue;
  const char* name = getenv( "TOUR" );
  char part[ 4096 ];
  snprintf( part, sizeof part, "%s.part", name );
  FILE* fp = fopen( part, "w" );
  eval->WriteTo( fp, indi );
  fclose( fp );
  rename( part, name );
}

TEnvironment::TEnvironment()"""


def change(file, old, new):
    text = file.read_text()
    assert old in text, f"{file}: {old!r} not found"
    file.write_text(text.replace(old, new, 1))


def build_eax(folder):
    for version in ("normal", "large", "large-ceil"):
        work = folder / version
        shutil.copytree(SOURCE / version.split("-")[0].title(), work, dirs_exist_ok=True)
        env = work / "env.cpp"
        change(env, "TEnvironment::TEnvironment()", KEEP)
        change(env, "this->SetAverageBest();", "this->SetAverageBest();\n    Keep( fEvaluator, tBest );")
        change(env, "this->GenerateKids( s );", "this->GenerateKids( s );\n      Keep( fEvaluator, tCurPop[ fIndexForMating[ s ] ] );")
        # the first tours of the population count too
        second = "    fEvaluator->TranceLinkOrder( tCurPop[ i ] );  // Large \n" if version != "normal" else ""
        first = "    tKopt->DoIt( tCurPop[ i ] );           /* Apply the local search with the 2-opt neighborhood */ \n"
        change(env, first + second, first + second + "    Keep( fEvaluator, tCurPop[ i ] );\n")
        change(work / "main.cpp", "InitURandom();", 'InitURandom( atoi( getenv( "SEED" ) ) );')
        if version == "large-ceil":  # as its error message asks
            evaluator = work / "evaluator.cpp"
            change(evaluator, 'if( strcmp( fType, "EUC_2D" ) != 0 ){', "if( 0 ){")
            change(evaluator, "\n  d = (int)(sqrt((x[i]-x[j])*(x[i]-x[j])+(y[i]-y[j])*(y[i]-y[j]))+0.5); ",
                   "\n  d = (int)ceil(sqrt((x[i]-x[j])*(x[i]-x[j])+(y[i]-y[j])*(y[i]-y[j])));")
        sources = [f"{name}.cpp" for name in "main env cross evaluator indi rand kopt sort".split()]
        subprocess.run(["g++", "-o", "jikken", "-O3", "-w", *sources, "-lm"], cwd=work, check=True)


def version_for(cities, metric, available):
    """The normal version keeps two tables of cities x cities ints, per copy."""
    copy = 8 * cities**2 + 200 * 2**20
    if copy <= COPY_LIMIT and 4 * copy + 2**30 <= available:
        return "normal"
    return "large-ceil" if metric == "CEIL_2D" else "large"


def available():
    line = next(line for line in open("/proc/meminfo") if line.startswith("MemAvailable"))
    return 1024 * int(line.split()[1])


def start_eax(binary, file, population, kids, seed, core, folder):
    """The best tour so far is in folder/tour{seed}. Far more trials than any time limit allows: it starts again."""
    args = [binary / "jikken", 1_000_000, f"log{seed}", population, kids, file]  # it has 80 bytes for the log's name
    return subprocess.Popen([*LIMIT, "taskset", "-c", str(core), *map(str, args)], stdout=subprocess.DEVNULL,
                            stderr=subprocess.DEVNULL, cwd=folder, env=os.environ | {"SEED": str(seed), "TOUR": str(folder / f"tour{seed}")})


def cost_of_eax(data, text):
    return bench.score(*data, [int(city) - 1 for city in text.split()[2:]])


def measure_eax(binaries, file, setting, seed, times):
    data = bench.load(file.stem)
    version = version_for(len(data[0]), data[1], available())
    population, kids = map(int, setting.split()[1].split("/"))
    with tempfile.TemporaryDirectory(dir=crossing.WORK) as folder:
        folder = Path(folder)
        began = time.monotonic()
        seeds = [10 * seed + copy for copy in range(4)]
        running = [start_eax(binaries / version, file, population, kids, s, core, folder) for core, s in enumerate(seeds)]
        tours_at = {}
        for limit in times:
            time.sleep(max(0, began + limit - time.monotonic()))
            tours_at[limit] = [out.read_text() for s in seeds if (out := folder / f"tour{s}").exists()]
        died = [code for process in running if (code := process.poll()) not in (None, 0)]
        for process in running:
            process.kill()
            process.wait()
    costs = {str(limit): min((cost_of_eax(data, text) for text in texts), default=None) for limit, texts in tours_at.items()}
    return dict(costs=costs, version=version, died=died)


def measure_solve(file, seed, seconds):
    """Its tour only counts if solve took no longer than the limit, plus a little for stopping."""
    data = bench.load(file.stem)
    with tempfile.TemporaryDirectory(dir=crossing.WORK) as folder:
        out = Path(folder) / "tour"
        args = [crossing.LIB_RUN, file, "tour", seconds, seed, out, 4]
        try:
            done = subprocess.run([*LIMIT, "taskset", "-c", "0-3", *map(str, args)],
                                  capture_output=True, text=True, timeout=2 * seconds + 60)
        except subprocess.TimeoutExpired:
            return dict(costs={str(seconds): None}, wall=None)
        if not out.exists():  # it broke, which is not the same as being too slow
            raise RuntimeError(f"no tour, exit {done.returncode}: {done.stderr[-300:]}")
        cost = bench.score(*data, [int(city) for city in out.read_text().split()])
    wall = float(done.stderr.split("wall=")[-1].split()[0])
    return dict(costs={str(seconds): cost if wall <= 1.05 * seconds + 0.1 else None}, wall=wall)


def whole_plan():
    """(solver, file, seed, times)"""
    inst = crossing.WORK / "inst"
    for names, times, settings in ((SMALL, TIMES, SETTINGS), (LARGE, LARGE_TIMES, SETTINGS[1:2])):
        for name in names:
            file = inst / f"{name}.tsp"
            for seconds in times:
                yield "solve", file, 1, [seconds]
            for population, kids in settings:
                yield f"eax {population}/{kids}", file, 1, TINY_TIMES if population == 10 else times


def run(results, plan, binaries=BUILT):
    """A failed run is written down and tried again by the next call."""
    key = lambda solver, name, seed, times: (solver, name, seed, tuple(str(t) for t in times))
    finished = {key(r["solver"], r["name"], r["seed"], r["costs"]) for r in crossing.read(results) if "costs" in r}
    for solver, file, seed, times in plan:
        if key(solver, file.stem, seed, times) in finished:
            continue
        bench.INST = file.parent
        load = os.getloadavg()[0]
        try:
            found = measure_solve(file, seed, times[0]) if solver == "solve" else measure_eax(binaries, file, solver, seed, times)
        except Exception as error:  # an unattended night must go on
            found = dict(error=repr(error)[:400])
        with open(results, "a") as out:
            print(json.dumps(dict(solver=solver, name=file.stem, seed=seed, load=load, **found)), file=out)


def table(records):
    """Median percent above the best known tour; a missing tour counts as endlessly long."""
    cells = {}
    for r in records:
        for seconds, cost in r.get("costs", {}).items():
            excess = float("inf") if cost is None else 100 * (cost / BEST[r["name"]] - 1)
            cells.setdefault((r["name"], int(seconds)), {}).setdefault(r["solver"], {})[r["seed"]] = excess
    show = lambda value: "-" if value is None else "no tour" if value == float("inf") else f"{value:.3f}"
    head = ["Instance", "Time", "solve", "GA-EAX, best setting", *NAMES]
    lines = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    order = list(dict.fromkeys(r["name"] for r in records))
    for name, seconds in sorted(cells, key=lambda cell: (order.index(cell[0]), cell[1])):
        median = {solver: statistics.median(seeds.values()) for solver, seeds in cells[name, seconds].items()}
        tried = [solver for solver in NAMES if solver in median]
        best = min(tried, key=median.get, default=None)
        setting = "" if best is None or median[best] == float("inf") else f" ({best.split()[1]})"
        row = [name, f"{seconds} s", show(median.get("solve")), show(median.get(best)) + setting]
        lines.append("| " + " | ".join(row + [show(median.get(solver)) for solver in NAMES]) + " |")
    return "\n".join(lines)


def main(mode, results=None):
    held = [open(lock, "a") for lock in crossing.LOCKS]
    for lock in held if mode != "report" else []:
        fcntl.flock(lock, fcntl.LOCK_EX)  # nothing else may measure or build meanwhile
    if mode == "prepare":
        build_eax(BUILT)
        subprocess.run(["cargo", "build", "--release", "--manifest-path", HERE / "lib-run/Cargo.toml"], check=True)
        return
    if mode == "run":
        run(results, whole_plan())
    records = crossing.read(results)
    print(table(records))
    walls = [(r["wall"] - int(seconds), r["name"], seconds) for r in records if r.get("wall") for seconds in r["costs"]]
    print("solve's longest time over the limit:", max(walls, default=None))
    print("Versions used:", sorted({(r["name"], r["version"]) for r in records if "version" in r}))
    print("Highest load before a run:", max(r["load"] for r in records))
    print("Failed runs:", [r for r in records if "error" in r])
    print("Copies that died:", [(r["solver"], r["name"], r["seed"], r["died"]) for r in records if r.get("died")])


if __name__ == "__main__":
    main(*sys.argv[1:])
