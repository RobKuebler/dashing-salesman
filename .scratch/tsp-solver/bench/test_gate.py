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
