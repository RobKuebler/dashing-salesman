"""uv run --no-project --with numpy --with pytest pytest -q test_million.py"""
import re
import sys
import time

import pytest

import million

from million import commands, report, run, until_said


def record(solver, seed, cost, peak_mb=100, oom=0, wall=1.0, exits=(0,)):
    return dict(solver=solver, name="E1", seconds=20, seed=seed, cost=cost, wall=wall, peak_mb=peak_mb, oom=oom, exits=list(exits), commit="abc")


def test_report_gives_percent_above_the_best_tour_and_the_peak_memory():
    records = [record("solve", 1, 101, peak_mb=900), record("solve", 2, 103, peak_mb=700), record("linkern", 1, 100),
               record("linkern", 2, None), record("lkh-3.0.15", 1, None, oom=1, peak_mb=6000, exits=[137]), record("lkh-3.0.15", 2, 100)]
    lines = report(records).splitlines()
    # By hand: the best tour is 100, so solve is 1 and 3 percent above it. One seed without a tour means no tour.
    assert "| E1 | 20 s | 2.000 (900 MB, 1 s) | no tour (100 MB, 1 s) | no tour, over 5 GB (6000 MB, 1 s) | - |" in lines
    assert "Did not fit into the 5 GB limit: lkh-3.0.15 E1 20 s seed 1" in lines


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


def test_commands_follow_the_rules_of_tickets_19_and_22(tmp_path):
    for version in ("3.0.15", "2.0.12"):
        [(_, command)] = commands(f"lkh-{version}", "x.tsp", 100, 3, tmp_path, 2.5)
        assert command[:3] == ["taskset", "-c", "0-3"] and f"LKH-{version}-Threads" in str(command[3])
        par = command[4].read_text().splitlines()
        # Nine tenths of the time, the rest is for merging, and reading on top.
        assert {"THREADS = 4", "RUNS = 4", "SEED = 30", "TOTAL_TIME_LIMIT = 92.5", "SUBGRADIENT = NO"} <= set(par)
    copies = commands("linkern", "x.tsp", 100, 3, tmp_path, 2.5)
    assert [c[2] for _, c in copies] == [0, 1, 2, 3] and len({out for out, _ in copies}) == 4
    assert all(c[c.index("-t") + 1] == 90 for _, c in copies)  # reading is not in linkern's own limit
    assert commands("solve", "x.tsp", 100, 3, tmp_path, 2.5)[0][1][-4:] == [100, 3, tmp_path / "tour", 4]


def test_a_run_is_killed_at_the_deadline_of_ticket_19_plus_its_reading_time(monkeypatch):
    seen = []
    monkeypatch.setattr(million, "commands", lambda *_: [])
    monkeypatch.setattr(million, "run", lambda commands, deadline, *_: seen.append(deadline) or dict(exits=[]))
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    result = million.measure("linkern", "E1000000.11", 100, 1, 2.5)
    assert seen == [113.5] and result["read"] == 2.5


def test_a_solver_that_ends_without_writing_a_tour_has_no_tour(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", script("pass"))])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    assert million.measure("lkh-3.0.15", "E1000000.11", 1, 1, 0)["cost"] is None


def test_a_solver_that_crashes_has_no_tour_and_the_night_goes_on(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", script("raise SystemExit(1)"))])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    result = million.measure("lkh-3.0.15", "E1000000.11", 1, 1, 0)
    assert result["cost"] is None and result["exits"] == [1]
    assert "| E1 | 20 s | - | - | no tour, exit 1 (100 MB, 1 s) | - |" in report([record("lkh-3.0.15", 1, None, exits=[1])])


def test_a_missing_program_stops_instead_of_filling_the_table(monkeypatch, tmp_path):
    monkeypatch.setattr(million, "commands", lambda *_: [(tmp_path / "none", [tmp_path / "no-such-solver"])])
    monkeypatch.setattr(million.bench, "load", lambda name: None)
    with pytest.raises(SystemExit):
        million.measure("lkh-3.0.15", "E1000000.11", 1, 1, 0)


def test_reading_ends_when_the_program_says_so_and_the_program_is_stopped(tmp_path):
    # No newline after "done", and a program that would go on for a minute.
    code = "import sys, time; print('Reading x ... ', end='', flush=True); time.sleep(1); print('done', end='', flush=True); time.sleep(60)"
    began = time.perf_counter()
    taken, said = until_said(script(code), rb"Reading x \.\.\. done", tmp_path)
    assert 1 <= taken < 3 and said and time.perf_counter() - began < 5


def test_linkern_reading_is_what_came_before_the_kd_tree(tmp_path, monkeypatch):
    monkeypatch.setattr(million, "until_said", lambda *_: (2.5, re.search(million.SAID["linkern"], b"Time to build kdtree: 1.75\n")))
    assert million.time_to_read("linkern", "x.tsp", tmp_path) == 0.75
