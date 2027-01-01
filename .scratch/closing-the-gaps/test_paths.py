"""Ticket 22. Needs the programs in bench/work, lib-run built.

PYTHONPATH=$W/venv/lib/python3.14/site-packages uv run --offline --no-project --python 3.14 --with pytest pytest -q test_paths.py
"""
import json
from itertools import permutations

import numpy as np
import pytest

import paths

CITIES = np.random.default_rng(22).integers(0, 1_000_000, (9, 2)).astype(float)  # large, so that fast-tsp has to scale them down
MATRIX = paths.bench.full_matrix(CITIES, "EUC_2D", np.int64)


def optimum(mode):
    """By trying every path."""
    fits = (p for p in permutations(range(9)) if mode == "free" or (p[0], p[-1]) == (0, 8))
    return min(sum(MATRIX[a, b] for a, b in zip(p, p[1:])) for p in fits)


@pytest.mark.parametrize("mode", paths.MODES)
def test_the_best_round_trip_with_the_added_city_is_the_best_path(mode):
    converted = paths.add_city(MATRIX, mode)
    tours = ([0, *p] for p in permutations(range(1, 10)))
    best = min(tours, key=lambda t: converted[t, t[1:] + t[:1]].sum())
    assert paths.cost_of(CITIES, best, mode) == optimum(mode)


def test_a_round_trip_over_the_locked_edge_is_cut_there_in_both_directions():
    for tour in ([3, 8, 0, 1, 2, 4, 5, 6, 7], [7, 6, 5, 4, 2, 1, 0, 8, 3]):
        assert paths.decode(tour, 9, "fixed") == [0, 1, 2, 4, 5, 6, 7, 3, 8]


def test_a_tour_that_does_not_join_the_two_ends_is_no_path():
    with pytest.raises(ValueError):
        paths.cost_of(CITIES, [0, 1, 8, 2, 3, 4, 5, 6, 7], "fixed")


def instance(folder, cities):
    lines = [f"{i} {x:.0f} {y:.0f}" for i, (x, y) in enumerate(cities, 1)]
    file = folder / f"S{len(cities)}.tsp"
    head = [f"NAME : S{len(cities)}", "TYPE : TSP", f"DIMENSION : {len(cities)}", "EDGE_WEIGHT_TYPE : EUC_2D", "NODE_COORD_SECTION"]
    file.write_text("\n".join(head + lines + ["EOF\n"]))
    return file


@pytest.mark.parametrize("solver", paths.SOLVERS)
@pytest.mark.parametrize("mode", paths.MODES)
def test_every_solver_finds_the_optimal_path_of_a_small_instance(solver, mode, tmp_path):
    file = instance(tmp_path, CITIES)
    assert paths.measure(solver, file, mode, 1, 1, paths.LKH_MATRIX["ALPHA prices=NO WALK"])["cost"] == optimum(mode)


@pytest.mark.parametrize("setting", paths.LKH_MATRIX)
def test_every_lkh_setting_for_matrices_is_accepted(setting, tmp_path):
    assert paths.measure("lkh", instance(tmp_path, CITIES), "free", 1, 1, paths.LKH_MATRIX[setting])["cost"] == optimum("free")


def test_the_lkh_setting_with_the_fewest_missing_paths_then_the_shortest_is_taken():
    run = lambda setting, kind, cost: dict(setting=setting, n=200, seconds=1, kind=kind, cost=cost)
    runs = [run("a", "E", 100), run("a", "C", None), run("b", "E", 110), run("b", "C", 200), run("c", "E", 105), run("c", "C", 200)]
    assert paths.best_settings(runs) == {(200, 1): "c"}


def test_only_large_matrix_runs_count_as_affected_by_reading():
    assert paths.affected("linkern", "fixed", 5000) and paths.affected("lkh", "free", 5000) and paths.affected("ortools", "fixed", 5000)
    assert not paths.affected("lkh", "fixed", 5000) and not paths.affected("linkern", "free", 1000) and not paths.affected("solve", "free", 5000)


@pytest.mark.parametrize("solver", ["linkern", "lkh"])
def test_only_parsing_is_measured_and_given_back(solver, tmp_path):
    paths.write_matrix(tmp_path / "dummy.tsp", paths.add_city(MATRIX, "free"))
    assert 0 < paths.time_to_parse(solver, tmp_path / "dummy.tsp", tmp_path) < 5
    assert paths.affected(solver, "free", 10_000)


def test_the_list_for_or_tools_holds_each_distance_only_once():
    rows = paths.shared_rows(MATRIX)
    assert rows == MATRIX.tolist()
    assert rows[0][1] is rows[1][0]


def test_a_solver_over_the_memory_limit_is_named_so_and_not_run_again(tmp_path, capsys):
    one = dict(kind="E", n=10_000, mode="free", seconds=1, seed=1, wall=3.0)
    runs = [one | dict(solver="solve", cost=100), one | dict(solver="ortools", cost=None, error="exit -9: ")]
    (tmp_path / "r.jsonl").write_text("".join(json.dumps(r) + "\n" for r in runs))
    paths.report(tmp_path / "r.jsonl")
    assert "| E10000 | 1 s | 0.00 | - | - | - | over 3 GB |" in capsys.readouterr().out
    assert paths.done(runs[1]) and not paths.done(one | dict(solver="lkh", cost=None, error="exit 1: "))


def test_a_run_with_another_allowance_is_measured_again():
    reading = {5000: dict(linkern=0.8, lkh=1.3, ortools=0)}
    one = dict(solver="linkern", n=5000, mode="free", cost=1)
    assert paths.finished(one | dict(read=0.8), reading)
    assert not paths.finished(one | dict(read=1.27), reading) and not paths.finished(one, reading)
    assert paths.finished(one | dict(solver="ortools", read=0), reading)
    assert paths.finished(one | dict(solver="solve"), reading) and paths.finished(one | dict(n=1000), reading)
