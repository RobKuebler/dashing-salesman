"""uv run --no-project --with numpy --with pytest pytest -q test_million.py"""
import sys

import pytest

import million

from million import commands, report, run


def record(solver, seed, cost, peak_mb=100, oom=0, wall=1.0, exits=(0,)):
    return dict(solver=solver, name="E1", seconds=20, seed=seed, cost=cost, wall=wall, peak_mb=peak_mb, oom=oom, exits=list(exits), commit="abc")


def test_report_gives_percent_above_the_best_tour_and_the_peak_memory():
    records = [record("solve", 1, 101, peak_mb=900), record("solve", 2, 103, peak_mb=700), record("linkern", 1, 100),
               record("linkern", 2, None), record("lkh", 1, None, oom=1, peak_mb=6000, exits=[137]), record("lkh", 2, 100)]
    lines = report(records).splitlines()
    # By hand: the best tour is 100, so solve is 1 and 3 percent above it. One seed without a tour means no tour.
    assert "| E1 | 20 s | 2.000 (900 MB, 1 s) | no tour (100 MB, 1 s) | no tour, over 8 GB (6000 MB, 1 s) |" in lines
    assert "Did not fit into the 8 GB limit: lkh E1 20 s seed 1" in lines


def script(code):
    return [sys.executable, "-c", code]


def test_run_kills_at_the_deadline_and_sums_the_memory_of_all_copies():
    hold = "import time; x = bytearray(200_000_000); x[::4096] = bytes(len(x[::4096])); time.sleep({})"
    result = run([script(hold.format(1)), script(hold.format(60))], deadline=3, limit="1G")
    assert result["exits"] == [0, 137]  # 128 + SIGKILL
    assert result["peak_mb"] >= 400 and result["oom"] == 0
    assert 3 <= result["wall"] < 10


def test_run_reports_a_copy_that_does_not_fit_into_the_limit():
    result = run([script("x = bytearray(500_000_000); x[::4096] = bytes(len(x[::4096]))")], deadline=20, limit="100M")
    assert result["oom"] >= 1 and result["exits"] == [137]


def test_commands_are_four_pinned_copies_with_their_own_seeds(tmp_path):
    copies = commands("lkh", "x.tsp", 20, 3, tmp_path)
    assert [c[2] for _, c in copies] == [0, 1, 2, 3]
    par = (tmp_path / "par31").read_text().splitlines()
    assert {"SEED = 31", "TOTAL_TIME_LIMIT = 20", "SUBGRADIENT = NO"} <= set(par)
    assert len({out for out, _ in commands("linkern", "x.tsp", 20, 3, tmp_path)}) == 4
    assert commands("solve", "x.tsp", 20, 3, tmp_path)[0][1][-3:] == [3, tmp_path / "tour", 4]


def test_a_solver_that_ends_without_writing_a_tour_has_no_tour(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", script("pass"))])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    assert million.measure("lkh", "E1000000.11", 1, 1)["cost"] is None


def test_a_solver_that_crashes_has_no_tour_and_the_night_goes_on(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", script("raise SystemExit(1)"))])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    result = million.measure("lkh", "E1000000.11", 1, 1)
    assert result["cost"] is None and result["exits"] == [1]
    assert "| E1 | 20 s | - | - | no tour, exit 1 (100 MB, 1 s) |" in report([record("lkh", 1, None, exits=[1])])


def test_a_missing_program_stops_instead_of_filling_the_table(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", [tmp_path / "no-such-solver"])])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    with pytest.raises(SystemExit):
        million.measure("lkh", "E1000000.11", 1, 1)
