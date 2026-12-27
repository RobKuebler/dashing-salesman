"""The gate's rules, scorer and lock, without running any solver:

    uv run --no-project --with numpy --with pytest pytest .scratch/tsp-solver/bench/test_gate.py
"""
import json, signal, subprocess, sys, time, zipfile
from pathlib import Path

import numpy as np
import pytest

import bench
import gate

CELL = ("fnl4461", "tour", 1)
REF = bench.REF["fnl4461"]


def runs(solver, excess, seeds=gate.FIRST, cell=CELL, ref=REF):
    instance, mode, budget = cell
    return [dict(solver=solver, instance=instance, mode=mode, budget=budget, seed=s, cost=ref * (1 + excess / 100))
            for s in seeds]


def statuses(records, cell=CELL, **kw):
    return {c["other"]: c["status"] for c in gate.evaluate([cell], records, **kw)}


@pytest.mark.parametrize(("proto", "limit"), [
    (0.0, 0.10), (0.2, 0.30), (0.4, 0.50),  # 0.10 points is the larger allowance
    (0.8, 1.00), (2.0, 2.50),               # 25% is
    (-0.05, 0.05),                          # better than the best known tour
])
def test_limit_against_the_prototype(proto, limit):
    assert gate.within_prototype(limit - 1e-6, proto)
    assert gate.within_prototype(limit, proto)
    assert not gate.within_prototype(limit + 1e-6, proto)


@pytest.mark.parametrize("rival", [0.0, 0.2, 2.0])
def test_limit_against_a_rival(rival):
    assert gate.within_rival(rival + 0.1 - 1e-6, rival)
    assert gate.within_rival(rival + 0.1, rival)
    assert not gate.within_rival(rival + 0.1 + 1e-6, rival)  # no 25% here


def test_passes_and_misses_on_the_median():
    records = runs("proto", 0.2) + runs("linkern", 0.2) + runs("fast-tsp", 0.2)
    good = runs("new", 0.2, [1, 2, 3]) + runs("new", 9, [4, 5])
    assert set(statuses(records + good).values()) == {"passed"}
    bad = runs("new", 0.2, [1, 2]) + runs("new", 9, [3, 4, 5])
    assert set(statuses(records + bad).values()) == {"missed, not repeated"}


def test_only_a_second_miss_counts_and_both_sides_are_repeated():
    first = runs("new", 0.5) + runs("proto", 0.2) + runs("linkern", 0.45) + runs("fast-tsp", 0.45)
    found = gate.evaluate([CELL], first)
    assert gate.misses(found) == [(CELL, ["new", "proto"])]
    assert gate.jobs(gate.misses(found), gate.REPEAT) == [(s, *CELL, seed) for seed in range(6, 16) for s in ("new", "proto")]

    better = first + runs("new", 0.3, gate.REPEAT) + runs("proto", 0.2, gate.REPEAT)
    assert statuses(better)["proto"] == "passed on repeat"
    again = first + runs("new", 0.5, gate.REPEAT) + runs("proto", 0.2, gate.REPEAT)
    assert statuses(again)["proto"] == "FAILED"
    # The repeat judges the ten new seeds alone, on both sides.
    prototype_luckier = first + runs("new", 0.5, gate.REPEAT) + runs("proto", 0.45, gate.REPEAT)
    assert statuses(prototype_luckier)["proto"] == "passed on repeat"
    # Nine seeds are not ten.
    short = first + runs("new", 0.3, range(6, 15)) + runs("proto", 0.2, gate.REPEAT)
    assert statuses(short)["proto"] == "missed, not repeated"
    assert gate.verdict(1, gate.evaluate([CELL], short)) == "NOT EVALUATED"


@pytest.mark.parametrize(("instance", "exempt"), [
    ("pla85900", {"linkern"}), ("xmc10150", {"fast-tsp", "proto"}), ("d18512", set()),
])
def test_exemptions(instance, exempt):
    cell = (instance, "tour", 10)
    ref = bench.REF[instance]
    records = [r for s, x in (("new", 1.0), ("proto", 1.0), ("linkern", 0.1), ("fast-tsp", 0.1))
               for r in runs(s, x, cell=cell, ref=ref)]
    found = statuses(records, cell)
    assert {o for o, s in found.items() if s == "exempt"} == exempt
    assert found["proto"] == ("exempt" if instance == "xmc10150" else "passed")
    assert all(found[o] == "missed, not repeated" for o in found if o != "proto" and o not in exempt)


def test_a_run_of_the_new_version_without_a_valid_tour_fails():
    records = runs("new", 0.0, [1, 2, 3, 4]) + runs("proto", 0.2) + runs("linkern", 0.2) + runs("fast-tsp", 0.2)
    bad = dict(solver="new", instance=CELL[0], mode="tour", budget=1, seed=5, error="not a valid tour")
    found = gate.evaluate([CELL], records + [bad])
    assert {c["status"] for c in found} == {"FAILED"}
    assert gate.verdict(1, found) == gate.verdict(2, found) == "FAILED"


def test_missing_runs_never_pass():
    records = runs("new", 0.0) + runs("proto", 0.2) + runs("linkern", 0.2)  # fast-tsp never ran
    assert gate.verdict(2, gate.evaluate([CELL], records)) == "NOT EVALUATED"
    broken = dict(solver="fast-tsp", instance=CELL[0], mode="tour", budget=1, seed=1, error="no tour")
    assert statuses(records + runs("fast-tsp", 0.2, [2, 3, 4, 5]) + [broken])["fast-tsp"] == "not evaluated"
    assert gate.verdict(1, gate.evaluate([CELL], [])) == "NOT EVALUATED"
    assert gate.verdict(3, []) == "NOT EVALUATED"


def test_paths_are_measured_against_the_best_of_all_runs():
    cell = ("E10k.0", "free", 1)
    records = runs("new", 0.25, cell=cell, ref=1e6) + runs("proto", 0.0, cell=cell, ref=1e6)
    assert statuses(records, cell)["proto"] == "missed, not repeated"
    assert gate.evaluate([cell], records)[0]["first"] == pytest.approx((0.25, 0.0))
    # A better path from a run at another budget moves both sides: (new - proto) stays, 25% of proto grows.
    other = dict(solver="proto", instance="E10k.0", mode="free", budget=10, seed=1, cost=990000)
    assert statuses(records + [other], cell)["proto"] == "passed"


def test_unavailable_path_modes_are_not_passed():
    cell = ("E10k.0", "start", 1)
    found = gate.evaluate([cell], runs("proto", 0.0, cell=cell, ref=1e6), unavailable=["start"])
    assert [c["status"] for c in found] == ["not available"]
    assert gate.verdict(3, found) == "NOT AVAILABLE"


def test_the_full_check_is_the_one_in_section_11():
    cells = gate.cells(short=False)
    # The groups: C10k, G3k and G10k as round trips at 1, 10 and 60 s, C31k and C100k at 10 and 60 s, C10k as paths.
    assert len(cells) == (6 + 3) * 3 + (5 + 2) * 2 + 2 * 3 * 2
    seconds = sum(job[3] for job in gate.first_jobs([(c, gate.references(c[0], c[1]) + ["new"]) for c in cells]))
    # Five seeds: 12,335 s on single instances. One seed: 9,264 s on the groups, 211 s of which the first ones include.
    assert seconds == 12_335 + 9_264 - 211


CLUSTERED = ["C10k.0"] + [f"C10k.{seed}" for seed in range(601, 612)]


def group_runs(excesses, seeds=(1,), names=CLUSTERED, mode="tour", budget=10):
    """The prototype finds the best tour everywhere, the new version ends the given percentages above it."""
    return [r for name, x in zip(names, excesses, strict=True) for solver, y in (("new", x), ("proto", 0.0))
            for r in runs(solver, y, seeds, (name, mode, budget), bench.REF.get(name, 1e6) if mode == "tour" else 1e6)]


@pytest.mark.parametrize(("mode", "rule"), [("tour", 1), ("fixed", 3), ("start", 3), ("free", 3)])
def test_clustered_instances_are_compared_with_the_prototype_by_their_average(mode, rule):
    cell = ("C10k", mode, 10)
    [found] = gate.evaluate([cell], group_runs([1.2] + [0.0] * 11, mode=mode))
    assert (found["rule"], found["other"], found["status"]) == (rule, "proto", "passed")
    first = group_runs([1.3] + [0.0] * 11, mode=mode)
    assert statuses(first, cell) == {"proto": "missed, not repeated"}
    assert statuses(first + group_runs([1.2] + [0.0] * 11, gate.REPEAT, mode=mode), cell) == {"proto": "passed on repeat"}
    assert statuses(first + group_runs([1.3] + [0.0] * 11, gate.REPEAT, mode=mode), cell) == {"proto": "FAILED"}


@pytest.mark.parametrize("instance", ["C10k.0", "C31k.0", "C100k.0"])
def test_one_clustered_instance_alone_is_only_compared_with_linkern(instance):
    assert gate.references(instance, "tour") == ["linkern"]
    assert gate.references(instance[:-2], "tour") == ["proto"]  # its group


def run_coordinates_with(cells, cost, short=False):
    """run_coordinates with made-up costs. Returns the jobs of each call of measure, the report and the verdict."""
    done, calls = [], []

    def measure(todo):
        calls.append(todo)
        done.extend(dict(solver=s, instance=i, mode=m, budget=b, seed=seed, wall=b, cost=cost(s, i, b, seed))
                    for s, i, m, b, seed in todo)

    meta = dict(short=short, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    return calls, *gate.run_coordinates(meta, cells, measure, done, [])


@pytest.mark.parametrize("new", [0.0, 5.0])
def test_a_whole_coordinates_part(new):
    calls, text, passed = run_coordinates_with(gate.cells(False), lambda solver, instance, *_:
                                               bench.REF.get(instance, 1e6) * (1 + (new if solver == "new" else 0) / 100))
    assert passed == (new == 0.0) and f"Gate for coordinates: {'PASSED' if passed else 'NOT PASSED'}" in text
    assert "C31k: average over 12 instances, one seed each; after a miss, ten new seeds each." in text
    assert "stilt" not in text
    assert all(len(set(jobs)) == len(jobs) for jobs in calls)  # C10k.0 is measured once for both of its cells
    assert len(calls) == (1 if passed else 2)
    if not passed:  # everything missed: all cells again, with ten seeds each
        assert "repeated with ten new seeds: 53." in text


def test_a_repeat_of_one_instance_does_not_stand_for_its_group():
    one, group = ("C10k.0", "tour", 10), ("C10k", "tour", 10)

    def cost(solver, instance, budget, seed):
        ref = bench.REF.get(instance, 1e6)
        if instance == "C10k.0":  # misses against linkern
            return ref * (1.01 if solver == "new" else 1)
        return ref  # so the group is 1/12 behind on average and passes

    calls, text, _ = run_coordinates_with([one, group], cost)
    assert {job[1] for job in calls[0]} == set(CLUSTERED)
    assert {job[1] for job in calls[1]} == {"C10k.0"}
    assert "| 1 | C10k | tour | 10 s | proto | 0.083 | 0.000 | - | - | passed |" in text
    assert "| 2 | C10k.0 | tour | 10 s | linkern | 1.000 | 0.000 | 1.000 | 0.000 | FAILED |" in text


def test_the_short_mode_measures_all_modes_and_fails_a_broken_path():
    def cost(solver, *_):
        return REF if solver != "new" else 1.001 * REF

    calls, text, passed = run_coordinates_with(gate.cells(True), cost, short=True)
    assert not passed and {job[2] for job in calls[0]} == {"tour", *gate.PATHS}
    cell = ("pcb3038", "fixed", 1)
    broken = [dict(solver="new", instance="pcb3038", mode="fixed", budget=1, seed=s, error="not a valid tour") for s in gate.FIRST]
    assert statuses(broken + runs("proto", 0.0, cell=cell), cell) == {"proto": "FAILED"}


def test_a_better_path_in_the_repeat_never_undoes_a_miss():
    cell = ("E10k.0", "fixed", 1)
    first = runs("new", 1.27, cell=cell, ref=1e6) + runs("proto", 1.0, cell=cell, ref=1e6)
    assert statuses(first + runs("proto", 0.0, [99], cell, 1e6), cell) == {"proto": "missed, not repeated"}
    again = runs("new", 1.8, gate.REPEAT, cell, 1e6) + runs("proto", 1.2, gate.REPEAT, cell, 1e6)
    best = runs("proto", -0.3, [6], cell, 1e6)  # against it, the first round is within 25%
    assert statuses(first + again + best, cell) == {"proto": "FAILED"}


def test_every_instance_of_the_coordinates_gate_has_a_checksum():
    listed = {line.split()[1] for line in (gate.HERE / "INSTANCES.sha256").read_text().splitlines()}
    assert {gate.file_of(name) for cell in gate.cells(False) for name in gate.members(cell[0])} <= listed


def test_the_groups_have_twelve_instances_each():
    assert gate.members("C10k") == CLUSTERED
    assert all(len(gate.members(name)) == 12 for name in ("C31k", "C100k", "G3k", "G10k"))
    assert gate.members("pcb3038") == ["pcb3038"]


def bound_status(instance="E10k.0", mode="tour", cities=10_000, bound=None, wall=0.5, ref=None, **kw):
    ref = ref or gate.BOUND_REF.get(instance)
    record = dict(instance=instance, mode=mode, cities=cities, bound=ref / 1.005 if bound is None else bound, wall=wall)
    paths = [] if mode == "tour" else [dict(instance=instance, mode=mode, cost=ref)]
    [found] = gate.evaluate_bounds([(instance, mode)], [{**record, **kw}], paths)
    assert found["status"] == ("FAILED" if found["why"] else "passed")
    return found["why"] or found["status"]


def test_a_bound_above_the_best_known_tour_fails():
    ref = gate.BOUND_REF["E10k.0"]
    assert bound_status(bound=ref) == "passed"
    assert "above" in bound_status(bound=ref + 1)
    assert "above" in bound_status(bound=float("inf"))
    for mode in gate.PATHS:
        assert bound_status(mode=mode, ref=1e6, bound=1e6) == "passed"
        assert "above" in bound_status(mode=mode, ref=1e6, bound=1e6 + 1)
        assert "above" in bound_status(mode=mode, ref=1e6, bound=float("nan"))


def test_the_gap_of_a_bound_is_relative_to_the_bound():
    ref = gate.BOUND_REF["E10k.0"]
    assert bound_status(bound=ref / 1.00999) == "passed"
    assert "gap" in bound_status(bound=ref / 1.01001)
    assert bound_status("xmc10150", bound=gate.BOUND_REF["xmc10150"] / 1.0199) == "passed"
    assert "gap" in bound_status("xmc10150", bound=gate.BOUND_REF["xmc10150"] / 1.0201)
    assert "gap" in bound_status(bound=0.0)
    # The path to compare with is only the best one found, so it says nothing about the gap.
    assert bound_status(mode="free", ref=1e6, bound=0.9e6) == "passed"


@pytest.mark.parametrize(("cities", "limit"), [(3_038, 1), (10_000, 1), (10_150, 1), (18_512, 10), (100_000, 10)])
def test_time_limits_of_a_bound(cities, limit):
    assert bound_status(cities=cities, wall=limit) == "passed"
    assert "slow" in bound_status(cities=cities, wall=limit + 0.01)
    assert "slow" in bound_status(mode="free", ref=1e6, cities=cities, wall=limit + 0.01)


def test_bounds_that_are_missing_or_failed_never_pass():
    good = dict(instance="E10k.0", mode="tour", cities=10_000, bound=71_400_000.0, wall=0.5)
    cells = [("E10k.0", "tour"), ("E10k.0", "free")]
    verdict = lambda runs, paths=(): gate.verdict(gate.BOUND_RULE, gate.evaluate_bounds(cells, runs, paths))
    assert verdict([good]) == "NOT EVALUATED"
    free = {**good, "mode": "free"}
    assert verdict([good, free]) == "NOT EVALUATED"  # no path to compare with
    path = dict(instance="E10k.0", mode="free", cost=71_700_000)
    assert verdict([good, free], [path]) == "PASSED"
    assert verdict([good, free], [{**path, "cost": 71_000_000}]) == "FAILED"
    error = dict(instance="E10k.0", mode="tour", error="no bound")
    assert verdict([error, free], [path]) == "FAILED"


def test_the_bounds_are_those_of_section_11():
    cells = gate.bound_cells(short=False)
    tours = {i for i, mode in cells if mode == "tour"}
    assert tours == {"pcb3038", "fnl4461", "xmc10150", "E10k.0", "C10k.0", "d18512", "E31k.0", "C31k.0", "pla33810",
                     "pla85900", "E100k.0", "C100k.0"}
    assert tours == set(gate.BOUND_REF)
    assert {(i, mode) for i, mode in cells if mode != "tour"} == {(i, m) for i in ("E10k.0", "C10k.0") for m in gate.PATHS}


CORES_CELL = ("E100k.0", "free", 10)


def cores_runs(threads, costs, cell=CORES_CELL):
    instance, mode, budget = cell
    return [dict(solver="new", instance=instance, mode=mode, budget=budget, threads=threads, seed=seed, wall=budget, cost=cost)
            for seed, cost in zip(gate.CORES_SEEDS, costs)]


def test_several_cores_need_a_lower_median_cost():
    one = cores_runs(1, [1000, 1010, 1020])
    status = lambda several: gate.evaluate_cores([CORES_CELL], one + cores_runs(4, several))[0]["status"]
    assert status([1009, 900, 9999]) == "passed"
    assert status([1010, 900, 9999]) == "FAILED"  # level is not lower
    assert status([1011, 900, 9999]) == "FAILED"


def test_every_mode_has_its_own_verdict_for_several_cores():
    tours, paths = [[(i, mode, 10) for i in ("E100k.0", "pla85900")] for mode in ("tour", "free")]
    records = [r for cell in tours + paths for r in cores_runs(1, [10, 10, 10], cell)]
    records += [r for cell in tours + paths[:1] for r in cores_runs(4, [9, 9, 9], cell)]
    verdicts = lambda runs: [gate.verdict(mode, gate.evaluate_cores(tours + paths, runs)) for mode in ("tour", "free", "start")]
    assert verdicts(records) == ["PASSED", "NOT EVALUATED", "NOT EVALUATED"]
    assert verdicts(records + cores_runs(4, [11, 11, 11], paths[1])) == ["PASSED", "FAILED", "NOT EVALUATED"]
    # On either side, it is the version under test that found no tour.
    for threads in gate.CORES_THREADS:
        error = dict(instance="E100k.0", mode="tour", budget=10, threads=threads, seed=1, error="no tour")
        assert verdicts(records + [error])[0] == "FAILED"


def test_the_runs_on_several_cores_are_those_of_section_11():
    cells = gate.cores_cells(short=False)
    assert sorted(cells) == sorted((i, mode, 10) for i in ("E100k.0", "pla85900") for mode in ("tour", "fixed", "start", "free"))
    assert (gate.CORES_THREADS, list(gate.CORES_SEEDS)) == ((1, 4), [1, 2, 3])


def test_the_report_on_several_cores_names_every_mode():
    meta = dict(date="", short=False, version="", wheel="", sha256="", machine="", runner="", busy=[])
    cells = gate.cores_cells(short=False)
    records = [r for cell in cells for threads, cost in ((1, 1000), (4, 990)) for r in cores_runs(threads, [cost] * 3, cell)]
    text, passed = gate.report_cores(meta, gate.evaluate_cores(cells, records), records)
    assert "core 2" not in text and "WARNING" not in text
    assert passed and "| pla85900 | free | 10 s | 1000 | 990 | -1.000% | passed |" in text
    records[-1] = {**records[-1], "error": "no tour"}
    del records[-1]["cost"]
    text, passed = gate.report_cores(meta, gate.evaluate_cores(cells, records), records)
    assert not passed
    for mode, found in (("free", "FAILED"), ("start", "PASSED")):
        assert f"- Rule {mode}, lower median cost with 4 threads than with 1: **{found}**" in text
    assert "- pla85900 free, threads 4, seed 3: no tour" in text
    assert not gate.report_cores({**meta, "short": True}, gate.evaluate_cores(cells, records), records)[1]
    # If paths use one core after all, round trips are all that is checked.
    tours = [cell for cell in cells if cell[1] == "tour"]
    assert gate.report_cores(meta, gate.evaluate_cores(tours, records), records)[1]


@pytest.mark.parametrize("args, threads", [([], 1), (["4"], 4)])
def test_the_number_of_threads_reaches_solve(monkeypatch, tmp_path, args, threads):
    class Instance:
        def solve(self, budget, seed, threads):
            seen.update(budget=budget, seed=seed, threads=threads)
            return self
        order = np.arange(3)

    seen = {}
    monkeypatch.setattr(gate, "installed", lambda: None)
    monkeypatch.setattr(gate, "instance_of", lambda *_: Instance())
    monkeypatch.setattr(bench, "load", lambda _: (np.zeros((3, 2)), "EUC_2D"))
    monkeypatch.setattr(bench, "INST", None)  # child sets it
    gate.child("new", "inst", "a", "tour", "10", "2", str(tmp_path / "out"), *args)
    assert seen == dict(budget=10, seed=2, threads=threads)


def test_only_runs_on_several_cores_may_leave_the_one_core(monkeypatch, tmp_path):
    called = []

    def fake(cmd, **kw):
        called.append(cmd)
        raise RuntimeError("not run")

    monkeypatch.setattr(subprocess, "run", fake)
    monkeypatch.setattr(gate, "load", lambda name: (np.zeros((100_000, 2)), "EUC_2D"))
    ctx = dict(tmp=tmp_path, python=sys.executable, locks=[])
    assert "threads" not in gate.run(ctx, "new", "E100k.0", "free", 10, 1)
    assert [gate.run(ctx, "new", "E100k.0", "free", 10, 1, threads)["threads"] for threads in (1, 4)] == [1, 4]
    assert [(cmd[0], cmd[-1]) for cmd in called] == [("taskset", "1"), (sys.executable, "1"), (sys.executable, "4")]


def test_scorer_checks_paths_and_their_ends():
    square = np.array([(0, 0), (0, 1), (1, 1), (1, 0)], float)
    assert gate.cost_of(square, "EUC_2D", [0, 1, 2, 3], "tour") == 4
    assert gate.cost_of(square, "EUC_2D", [0, 1, 2, 3], "fixed") == 3
    assert gate.cost_of(square, "EUC_2D", [2, 1, 0, 3], "free") == 3
    for order, mode in [([1, 0, 2, 3], "start"), ([0, 1, 3, 2], "fixed"), ([0, 1, 2], "free"), ([0, 1, 1, 2], "tour")]:
        with pytest.raises(ValueError):
            gate.cost_of(square, "EUC_2D", order, mode)


def test_solvers_are_called_as_bench_calls_them(monkeypatch, tmp_path):
    called = []

    def fake(cmd, **kw):
        called.append([str(c) for c in cmd])
        raise RuntimeError("not run")

    monkeypatch.setattr(subprocess, "run", fake)
    monkeypatch.setattr(bench, "TMP", tmp_path)
    monkeypatch.setattr(bench, "INST", tmp_path)
    monkeypatch.setattr(bench, "load", lambda name: (np.zeros((3038, 2)), "EUC_2D"))
    gate.load.cache_clear()
    ctx = dict(tmp=tmp_path, linkern=bench.LINKERN, proto={"tour": bench.PROTO}, python=sys.executable, locks=[])
    for theirs, ours in (("proto-array", "proto"), ("linkern", "linkern")):
        for budget in (1, 60):
            called.clear()
            bench.run(theirs, "pcb3038", budget, 3)
            gate.run(ctx, ours, "pcb3038", "tour", budget, 3)
            old, new = called
            old[old.index("-o" if ours == "linkern" else "--out") + 1] = str(tmp_path / "tour")
            assert new == old
    gate.load.cache_clear()


def test_refuses_another_package_than_the_wheel(tmp_path):
    with zipfile.ZipFile(tmp_path / "w.whl", "w") as z:
        z.writestr("pkg/__init__.py", "a")
    (tmp_path / "pkg").mkdir()
    file = tmp_path / "pkg/__init__.py"
    found = dict(site=str(tmp_path), file=str(file))
    file.write_text("a")
    gate.check_installed(tmp_path / "w.whl", found)
    file.write_text("b")
    with pytest.raises(SystemExit):
        gate.check_installed(tmp_path / "w.whl", found)


@pytest.mark.parametrize("how", [signal.SIGKILL, signal.SIGINT, None])
def test_lock_refuses_a_second_start_and_does_not_stay_behind(tmp_path, how):
    path = tmp_path / "lock"
    code = f"import gate, pathlib, sys; f = gate.lock(pathlib.Path({str(path)!r})); print(flush=True); sys.stdin.read()"
    holder = subprocess.Popen([sys.executable, "-c", code], cwd=gate.HERE, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
    try:
        assert holder.stdout.readline()
        with pytest.raises(SystemExit, match="Another benchmark is running"):
            gate.lock(path)
    finally:
        if how is None:
            holder.stdin.close()
        else:
            time.sleep(0.1)
            holder.send_signal(how)
        holder.wait(10)
    gate.lock(path).close()
    assert path.exists()  # the file may stay; only the lock counts


FTV = ("ftv170", "tour", 1)


def asym(records, cell):
    return {(c["rule"], c["other"]): c["status"] for c in gate.evaluate_asym([cell], records)}


def asym_runs(new, proto, cell=FTV, ref=bench.REF["ftv170"], seeds=gate.FIRST):
    return runs("new", new, seeds, cell, ref) + runs("proto", proto, seeds, cell, ref)


@pytest.mark.parametrize(("budget", "limit"), [(1, 0.35), (10, 0.10)])
def test_the_limit_of_the_asymmetric_gate(budget, limit):
    cell = ("ftv170", "tour", budget)
    assert asym(asym_runs(limit, limit, cell), cell) == {(1, "proto"): "passed", (1, "limit"): "passed"}
    # A miss of the limit fails even if the prototype is just as bad, and is not repeated.
    over = asym(asym_runs(limit + 0.001, limit, cell), cell)
    assert over == {(1, "proto"): "passed", (1, "limit"): "FAILED"}
    assert gate.misses(gate.evaluate_asym([cell], asym_runs(limit + 0.001, limit, cell))) == []


def test_a_miss_against_the_prototype_on_the_six():
    first = asym_runs(0.3, 0.0)
    found = gate.evaluate_asym([FTV], first)
    assert gate.misses(found) == [(FTV, ["new", "proto"])]
    assert gate.verdict(1, found) == "NOT EVALUATED"
    again = asym_runs(0.3, 0.0, seeds=gate.REPEAT)
    assert asym(first + again, FTV) == {(1, "proto"): "FAILED", (1, "limit"): "passed"}
    assert gate.verdict(1, gate.evaluate_asym([FTV], first + again)) == "FAILED"


def test_the_additions_have_no_limit_and_their_own_rule():
    for cell, ref in [(("code253", "tour", 10), bench.REF["code253"]), (("stilt1000.20", "tour", 10), 1e6),
                      (("code253", "fixed", 1), 1e6)]:
        assert asym(asym_runs(5.0, 5.0, cell, ref), cell) == {(2, "proto"): "passed"}
        assert asym(asym_runs(7.0, 5.0, cell, ref), cell) == {(2, "proto"): "missed, not repeated"}
    # code253 is measured against its optimum, the others against the best of all runs.
    cell = ("code253", "tour", 10)
    assert gate.evaluate_asym([cell], asym_runs(5.0, 5.0, cell, bench.REF["code253"]))[0]["first"] == pytest.approx((5, 5))
    cell = ("stilt1000.20", "tour", 10)
    assert gate.evaluate_asym([cell], asym_runs(5.0, 5.0, cell, 1e6))[0]["first"] == pytest.approx((0, 0))


STILT = ("stilt1000", "fixed", 10)
STILT_NAMES = [f"stilt1000.{seed}" for seed in (20, *range(23, 34))]  # 21 and 22 were used before


def stilt_runs(excesses, seeds=(1,)):
    """The prototype finds the best path everywhere, the new version ends the given percentages above it."""
    return [r for name, x in zip(STILT_NAMES, excesses, strict=True)
            for r in runs("new", x, seeds, (name, "fixed", 10), 1e6) + runs("proto", 0.0, seeds, (name, "fixed", 10), 1e6)]


def test_the_twelve_stilt_instances_are_judged_by_their_average():
    # One instance far beyond the 0.10 points is fine if the average of the twelve is not beyond them.
    assert asym(stilt_runs([1.2] + [0.0] * 11), STILT) == {(2, "proto"): "passed"}
    assert asym(stilt_runs([1.3] + [0.0] * 11), STILT) == {(2, "proto"): "missed, not repeated"}
    # Ten new seeds decide after a miss, as everywhere.
    first = stilt_runs([1.3] + [0.0] * 11)
    assert asym(first + stilt_runs([1.2] + [0.0] * 11, gate.REPEAT), STILT) == {(2, "proto"): "passed on repeat"}
    assert asym(first + stilt_runs([1.3] + [0.0] * 11, gate.REPEAT), STILT) == {(2, "proto"): "FAILED"}


def test_a_path_the_new_version_cannot_solve_fails():
    cell = ("code253", "free", 1)
    broken = [dict(solver="new", instance="code253", mode="free", budget=1, seed=s, error="cannot handle paths")
              for s in gate.FIRST]
    found = gate.evaluate_asym([cell], broken + runs("proto", 0.0, cell=cell, ref=1e6))
    assert gate.verdict(2, found) == "FAILED"
    six = gate.evaluate_asym([FTV], broken + runs("proto", 0.0, cell=FTV))
    assert gate.verdict(1, six) == "NOT EVALUATED"  # no runs of the new version on this cell


def test_the_asymmetric_check_is_the_one_in_section_11():
    cells = gate.asym_cells(short=False)
    assert len(cells) == 6 * 2 + 2 * 4 * 2
    assert {c[0] for c in cells} == {"ftv170", "rbg443", "rtilt1000.20", "disk1000.20", "shop1000.20", "super1000.20",
                                     "code253", "stilt1000"}
    assert {(c[1], c[2]) for c in cells if c[0] == "stilt1000"} == {(m, b) for m in ("tour", *gate.PATHS) for b in (1, 10)}


@pytest.mark.parametrize("new", [0.0, 1.0])
def test_a_whole_asymmetric_part(new):
    meta = dict(short=False, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    done = []

    def measure(todo):
        for solver, instance, mode, budget, seed in todo:
            x = new if solver == "new" else 0.0
            done.append(dict(solver=solver, instance=instance, mode=mode, budget=budget, seed=seed, wall=budget,
                             cost=bench.REF.get(instance, 1e6) * (1 + x / 100) if mode == "tour" else 1e6 * (1 + x / 100)))

    text, passed = gate.run_asym(meta, gate.asym_cells(False), measure, done)
    assert passed == (new == 0.0)
    assert f"Gate for asymmetric instances: {'PASSED' if passed else 'NOT PASSED'}" in text
    # 20 cells with 5 seeds, and 8 with one seed on each of 12 stilt instances. After a miss, ten seeds on all of them.
    first, again = 2 * (20 * 5 + 8 * 12), 2 * 10 * (20 + 8 * 12)
    assert len(done) == (first if passed else first + again)
    assert f"repeated with ten new seeds: {0 if passed else 28}." in text


def test_a_better_path_in_the_repeat_does_not_undo_a_miss():
    first = stilt_runs([0.2] * 12)
    assert asym(first, STILT) == {(2, "proto"): "missed, not repeated"}
    # One path of the repeat is 1% better. Against it the first round is within 25%, but the repeat misses.
    again = stilt_runs([0.6] * 12, gate.REPEAT)
    better = [dict(record, cost=990_000) for record in again if record["solver"] == "proto" and record["seed"] == 6]
    again = [record for record in again if record["solver"] == "new" or record["seed"] != 6] + better
    assert asym(first + again, STILT) == {(2, "proto"): "FAILED"}


def test_every_matrix_has_a_checksum():
    listed = {line.split()[1] for line in (gate.HERE / "INSTANCES.sha256").read_text().splitlines()}
    assert {gate.file_of(name) for name in gate.MATRICES} <= listed
    assert gate.file_of("stilt1000.33") == "stilt1000.33.mat"


def test_the_report_says_that_stilt_is_an_average():
    meta = dict(short=False, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    text, _ = gate.report_asym(meta, gate.evaluate_asym([STILT], stilt_runs([0.6] + [0.0] * 11)), [], 0)
    assert "| 2 | stilt1000 | fixed | 10 s | proto | 0.050 | 0.000 | - | - | passed |" in text
    assert "stilt1000: average over 12 instances, one seed each; after a miss, ten new seeds each." in text


def test_after_a_miss_all_twelve_stilt_instances_are_repeated():
    calls = run_asym_with([STILT, FTV], lambda solver, *_: 1_002_000 if solver == "new" else 1e6)
    stilt = [[job for job in c if job[1] in STILT_NAMES] for c in calls]
    assert [len(c) for c in stilt] == [2 * 12, 2 * 12 * 10]
    assert {(job[0], job[1], job[4]) for job in stilt[1]} == {(s, n, k) for s in ("new", "proto") for n in STILT_NAMES for k in gate.REPEAT}


def test_matrix_paths_and_the_prototype_command(monkeypatch, tmp_path):
    matrix = np.array([[0, 1, 9], [9, 0, 1], [5, 9, 0]])
    assert gate.cost_of(matrix, "ATSP", [0, 1, 2], "tour") == 7
    assert gate.cost_of(matrix, "ATSP", [0, 1, 2], "fixed") == 2  # without the way back from 2 to 0
    called = []

    def fake(cmd, **kw):
        called.append([str(c) for c in cmd])
        raise RuntimeError("not run")

    monkeypatch.setattr(subprocess, "run", fake)
    monkeypatch.setattr(bench, "INST", tmp_path)
    monkeypatch.setattr(bench, "load", lambda name: (matrix, "ATSP"))
    gate.load.cache_clear()
    ctx = dict(tmp=tmp_path, proto={"mix": "proto"}, python=sys.executable, locks=[])
    for mode, path in [("tour", []), ("start", ["--path", "start", "--s", "0", "--e", "2"])]:
        gate.run(ctx, "proto", "code253", mode, 1, 3)
        cmd = called.pop()
        assert cmd[cmd.index("proto") + 1] == str(tmp_path / "code253.mat")
        assert cmd[cmd.index("--cand"):] == ["--cand", "8", "--mode", "mix", *path]
    gate.load.cache_clear()


def failed_run(seed, cell=FTV):
    instance, mode, budget = cell
    return dict(solver="new", instance=instance, mode=mode, budget=budget, seed=seed, error="no tour")


def test_one_failed_run_fails_the_limit_and_the_comparison():
    records = asym_runs(0.0, 0.0)[1:] + [failed_run(1)]  # new's seed 1 is the first record
    assert asym(records, FTV) == {(1, "proto"): "FAILED", (1, "limit"): "FAILED"}


def test_a_failed_repeat_run_does_not_change_the_limit():
    records = asym_runs(0.3, 0.0) + asym_runs(0.3, 0.3, seeds=range(7, 16)) + [failed_run(6)]
    assert asym(records, FTV) == {(1, "proto"): "FAILED", (1, "limit"): "passed"}


def test_the_short_asymmetric_check():
    assert gate.asym_cells(short=True) == [("ftv170", "tour", 1), ("code253", "tour", 1), ("code253", "fixed", 1),
                                           ("code253", "start", 1), ("code253", "free", 1)]


def run_asym_with(cells, cost, short=False):
    """run_asym with made-up costs. Returns the jobs of each call of measure."""
    meta = dict(short=short, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    done, calls = [], []

    def measure(todo):
        calls.append(todo)
        done.extend(dict(solver=s, instance=i, mode=m, budget=b, seed=seed, wall=b, cost=cost(s, b, seed))
                    for s, i, m, b, seed in todo)

    gate.run_asym(meta, cells, measure, done)
    return calls


def test_short_mode_repeats_one_cell_even_if_all_pass():
    cells = [("stilt1000.20", "tour", 1), ("stilt1000.20", "fixed", 1)]
    calls = run_asym_with(cells, lambda *_: 1e6, short=True)
    assert [len(c) for c in calls] == [20, 20]
    assert {job[1:4] for job in calls[1]} == {cells[0]}


def test_a_new_best_tour_in_a_repeat_can_call_for_another_round():
    one, ten = ("stilt1000.20", "tour", 1), ("stilt1000.20", "tour", 10)

    def cost(solver, budget, seed):
        if budget == 1:  # 0.09999 points above the prototype: passes by a hair
            return 1_000_999.9 if solver == "new" else 1e6
        if solver == "new":
            return 1_010_000  # misses
        return 999_000 if seed in gate.REPEAT else 1e6  # the repeat finds a better tour

    calls = run_asym_with([one, ten], cost)
    assert [{job[1:4] for job in c} for c in calls] == [{one, ten}, {ten}, {one}]


# ---- The exact solve ----

def exact_run(row, symmetric=True, proven=True, goal=False, budget=10):
    ref = row["reference"]
    return dict(solver="exact", instance=row["file"], budget=budget, goal=goal, symmetric=symmetric, wall=1.0,
                cost=ref, reported=ref, bound=ref if proven else ref - 1, proven=proven)


def row(file="a.tsp", cities=50, reference=1000, optimal=True):
    return dict(file=file, cities=cities, reference=reference, optimal=optimal)


def test_the_instances_and_groups_of_the_exact_gate():
    rows = gate.exact_rows(short=False)
    assert len(rows) == 143
    assert {r["file"] for r in gate.exact_rows(short=True)} == {"berlin52.tsp", "br17.mat"}
    assert {r["file"] for r in rows if not r["optimal"]} == {"E200.4.tsp", "C200.4.tsp"}
    assert set(gate.GOAL_FILES) <= {r["file"] for r in rows}
    # The table and budgets of spec section 11, so that nobody lowers a minimum in passing.
    assert gate.GROUPS == [(True, 0, 107, 55, 51), (True, 108, 160, 19, 14), (False, 0, 60, 13, 10),
                           (False, 61, 107, 26, 20), (False, 253, 443, 6, 4)]
    assert (gate.EXACT_BUDGET, gate.GOAL_BUDGET) == (10, 60)


@pytest.mark.parametrize(("change", "why"), [
    (dict(), ""),
    (dict(cost=1001, reported=1001, bound=1001), "bound above the reference, wrong proof"),
    (dict(cost=1001, reported=1001, bound=999), "wrong proof"),
    (dict(cost=1001, reported=1001, bound=999, proven=False), ""),
    (dict(proven=False, bound=1001, cost=1002, reported=1002), "bound above the reference"),
    (dict(bound=float("nan")), "bound above the reference, bound above its own tour"),
    (dict(cost=999, reported=999, bound=999), "tour below the optimum"),
    (dict(reported=999), "the cost is not that of the tour"),
])
def test_what_is_wrong_in_an_exact_run(change, why):
    assert gate.wrong_in(row(), {**exact_run(row()), **change}) == why


def test_without_an_optimum_a_cheaper_proof_is_right_but_a_higher_bound_is_not():
    open_ = row(optimal=False)
    assert not gate.wrong_in(open_, {**exact_run(open_), "cost": 990, "reported": 990, "bound": 990})
    assert "bound above" in gate.wrong_in(open_, {**exact_run(open_), "proven": False, "cost": 1002,
                                                  "reported": 1002, "bound": 1001})


def made_up_group(symmetric, low, high, size):
    return [row(f"{symmetric}-{low}-{i}", max(low, 14), 1000) for i in range(size)]


@pytest.mark.parametrize(("rule", "group"), list(enumerate(gate.GROUPS, 2)))
def test_each_group_needs_its_minimum(rule, group):
    symmetric, low, high, size, least = group
    rows = made_up_group(symmetric, low, high, size)

    def status(proven, **kw):
        runs = [{**exact_run(r, symmetric, i < proven), **kw} for i, r in enumerate(rows)]
        return gate.verdict(rule, gate.evaluate_exact(rows, runs))

    assert status(least) == status(size) == "PASSED"
    assert status(least - 1) == "FAILED"
    assert status(size, wall=10) == "PASSED"
    assert status(size, wall=10.01) == "FAILED"  # a proof after 10 s does not count
    short = gate.evaluate_exact(rows, [exact_run(r, symmetric) for r in rows[1:]])
    assert gate.verdict(rule, short) == "NOT EVALUATED"
    assert gate.verdict(1, short) == "NOT EVALUATED"


def test_errors_and_wrong_claims_fail_the_first_rule():
    rows = [row("a.tsp"), row("b.tsp")]
    good = [exact_run(r) for r in rows]
    assert gate.verdict(1, gate.evaluate_exact(rows, good)) == "PASSED"
    error = dict(instance="b.tsp", goal=False, symmetric=True, error="no tour", budget=10)
    assert gate.verdict(1, gate.evaluate_exact(rows, [good[0], error])) == "FAILED"
    # A wrong claim in a run for the goals fails too; a missing result there does not.
    bad = exact_run(rows[0], goal=True)
    bad.update(cost=1001, reported=1001, bound=1001)
    assert gate.verdict(1, gate.evaluate_exact(rows, good + [bad])) == "FAILED"
    assert gate.verdict(1, gate.evaluate_exact(rows, good + [{**error, "goal": True}])) == "PASSED"


@pytest.mark.parametrize("proven", [True, False])
def test_a_whole_exact_part(proven):
    rows = [r for symmetric, low, high, size, _ in gate.GROUPS for r in made_up_group(symmetric, low, high, size)]
    rows[0] = row("pr76.tsp", 76)
    rows.append(row("big.mat", 171))
    rows_symmetric = {r["file"]: not r["file"].startswith(("False", "big")) for r in rows}
    meta = dict(short=False, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    done = []

    def solve(r, budget, goal):
        done.append((r["file"], budget, goal))
        return exact_run(r, rows_symmetric[r["file"]], proven or goal, goal, budget)

    text, passed = gate.run_exact(meta, rows, solve)
    assert passed == proven
    goals = [f for f, budget, goal in done if goal]
    assert all(budget == 60 for _, budget, goal in done if goal)
    if proven:
        assert goals == []
    else:
        # pr76 and every asymmetric instance of 100 to 200 cities that was not proven at 10 s
        assert goals == ["pr76.tsp", "big.mat"]
        assert "2 of 2 proven within 60 s" in text


def test_a_wrong_proof_is_not_counted_in_its_group():
    symmetric, low, high, size, least = gate.GROUPS[0]
    rows = made_up_group(symmetric, low, high, size)
    runs = [exact_run(r, symmetric, i < least) for i, r in enumerate(rows)]
    assert gate.verdict(2, gate.evaluate_exact(rows, runs)) == "PASSED"
    runs[0].update(cost=1001, reported=1001, bound=999)
    assert gate.verdict(2, gate.evaluate_exact(rows, runs)) == "FAILED"


@pytest.mark.parametrize(("cities", "goal"), [(99, False), (100, True), (200, True), (201, False)])
def test_the_asymmetric_goals_are_those_of_100_to_200_cities(cities, goal):
    assert gate.is_goal(row("a.mat", cities), {"symmetric": False}) == goal
    assert not gate.is_goal(row("a.tsp", cities), {"symmetric": True})


def test_the_short_mode_has_its_own_budget_and_tries_the_goal_step():
    meta = dict(short=True, budget=2, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    rows, done = [row("berlin52.tsp", 52), row("br17.mat", 17)], []

    def solve(r, budget, goal):
        done.append((r["file"], budget, goal))
        return exact_run(r, goal=goal, budget=budget)

    text, passed = gate.run_exact(meta, rows, solve)
    assert done == [("berlin52.tsp", 2, False), ("br17.mat", 2, False), ("berlin52.tsp", 2, True)]
    assert not passed and "no gate verdict (short mode)" in text


def test_a_late_run_is_warned_about():
    meta = dict(short=False, date="d", version="v", wheel="w", sha256="s", machine="m", runner="r", busy=[])
    for wall, warned in [(10.7, False), (10.8, True)]:
        text, _ = gate.run_exact(meta, [row()], lambda r, budget, goal: {**exact_run(r, goal=goal), "wall": wall})
        assert ("WARNING" in text) == warned


@pytest.mark.parametrize(("name", "text", "tour", "cost", "symmetric"), [
    ("s.mat", "3 0\n0 2 3\n2 0 4\n3 4 0\n", [0, 1, 2], 9, True),
    ("a.mat", "3 0\n0 2 3\n5 0 4\n6 7 0\n", [0, 1, 2], 12, False),
    ("s.tsp", "EDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION\n1 0 0\n2 3 0\n3 3 4\nEOF\n", [2, 0, 1], 12, True),
])
def test_an_exact_run_is_scored_from_its_tour(monkeypatch, tmp_path, name, text, tour, cost, symmetric):
    (tmp_path / name).write_text(text)
    ctx = dict(tmp=tmp_path, exact=tmp_path, python=sys.executable, locks=[7])
    inst = bench.INST

    def fake(cmd, **kw):
        cmd = [str(c) for c in cmd]
        assert cmd[cmd.index("exact-child") + 1:-1] == [str(tmp_path), name, "10"]
        assert kw["pass_fds"] == [7]  # the solver must hold the lock
        # The package claims a cost that is not the tour's.
        Path(cmd[-1]).write_text(json.dumps(dict(wall=1, tour=tour, reported=1, bound=1, proven=True)))
        return subprocess.CompletedProcess(cmd, 0, "", "")

    monkeypatch.setattr(subprocess, "run", fake)
    found = gate.solve_one(ctx, row(name, 3), 10, False)
    assert (found["cost"], found["reported"], found["symmetric"], bench.INST) == (cost, 1, symmetric, inst)


def test_an_exact_run_without_a_valid_tour_is_an_error(monkeypatch, tmp_path):
    (tmp_path / "s.mat").write_text("3 0\n0 2 3\n2 0 4\n3 4 0\n")

    def fake(cmd, **kw):
        Path(cmd[-1]).write_text(json.dumps(dict(wall=1, tour=[0, 1, 1], reported=9, bound=9, proven=True)))
        return subprocess.CompletedProcess(cmd, 0, "", "")

    monkeypatch.setattr(subprocess, "run", fake)
    found = gate.solve_one(dict(tmp=tmp_path, exact=tmp_path, python="p", locks=[]), row("s.mat", 3), 10, False)
    assert "not a valid tour" in found["error"]


def test_refuses_an_exact_instance_with_another_checksum(monkeypatch, tmp_path):
    (tmp_path / "data/exact").mkdir(parents=True)
    for r in gate.exact_rows(short=True):
        (tmp_path / "data/exact" / r["file"]).write_text("changed")
    (tmp_path / "w.whl").write_text("")
    monkeypatch.setattr(gate, "LOCK", tmp_path / "lock")
    monkeypatch.setattr(gate, "busy", lambda: [])
    monkeypatch.setattr(sys, "argv", ["gate.py", "--part", "exact", "--short", "--wheel", str(tmp_path / "w.whl"),
                                      "--data", str(tmp_path / "data"), "--work", str(tmp_path / "work")])
    with pytest.raises(SystemExit, match="EXACT.sha256"):
        gate.main()
