"""The gate's rules, scorer and lock, without running any solver:

    uv run --no-project --with numpy --with pytest pytest .scratch/tsp-solver/bench/test_gate.py
"""
import signal, subprocess, sys, time, zipfile

import numpy as np
import pytest

import bench
import gate

CELL = ("pcb3038", "tour", 1)
REF = bench.REF["pcb3038"]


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
    ("pla85900", {"linkern"}), ("xmc10150", {"fast-tsp"}), ("d18512", set()),
])
def test_exemptions(instance, exempt):
    cell = (instance, "tour", 10)
    ref = bench.REF[instance]
    records = [r for s, x in (("new", 1.0), ("proto", 1.0), ("linkern", 0.1), ("fast-tsp", 0.1))
               for r in runs(s, x, cell=cell, ref=ref)]
    found = statuses(records, cell)
    assert {o for o, s in found.items() if s == "exempt"} == exempt
    assert found["proto"] == "passed"  # rule 1 has no exemptions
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
    assert len(cells) == 6 * 3 + 5 * 2 + 2 * 3 * 2
    seconds = sum(c[2] * len(gate.references(c[0], c[1]) + ["new"]) for c in cells) * len(gate.FIRST)
    assert seconds / 3600 == pytest.approx(3.81, abs=0.01)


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
                                     "code253", "stilt1000.20"}
    assert {(c[1], c[2]) for c in cells if c[0] == "stilt1000.20"} == {(m, b) for m in ("tour", *gate.PATHS) for b in (1, 10)}
    assert sum(c[2] * 2 * len(gate.FIRST) for c in cells) == 1540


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
    assert len(done) == (280 if passed else 280 * 3)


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
