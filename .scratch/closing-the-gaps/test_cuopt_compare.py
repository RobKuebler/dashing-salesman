"""uv run --no-project --with numpy --with pytest pytest -q test_cuopt_compare.py"""
import json

import numpy as np

from cuopt_compare import matrix, reason, report, tour


def test_matrix_holds_the_distances_that_score_the_tour():
    # 3-4-5 triangle shrunk so that rounding and rounding up differ
    xy = np.array([(0, 0), (0.3, 0.4), (0, 0.4)])
    assert matrix(xy, "CEIL_2D").tolist() == [[0, 1, 1], [1, 0, 1], [1, 1, 0]]
    assert matrix(xy, "EUC_2D").tolist() == [[0, 1, 0], [1, 0, 0], [0, 0, 0]]
    assert matrix(xy, "EUC_2D").dtype == np.float32


def test_route_of_one_vehicle_becomes_a_tour():
    # cuOpt's route starts and ends at the depot, city 0
    assert tour([0, 2, 1, 3, 0]) == [0, 2, 1, 3]


def test_reason_tells_the_two_memories_apart():
    assert reason(1, "RuntimeError: std::bad_alloc: out_of_memory: CUDA error") == "GPU memory"
    assert reason(1, "numpy._core._exceptions._ArrayMemoryError: Unable to allocate 37.3 GiB") == "host RAM"
    assert reason(137, "") == reason(-9, "") == "host RAM"
    assert reason(1, "Traceback\nValueError: boom\n") == "other: ValueError: boom"


def test_report_counts_no_late_tour_and_lists_the_sizes_that_failed(tmp_path, capsys):
    run = dict(name="berlin52", cities=52, budget=1, load=0.5)
    lines = [
        run | dict(solver="solve", seed=1, cost=7542, wall=1.0),
        run | dict(solver="cuopt", seed=1, cost=8296, wall=1.5, gpu="GTX 1650, 4096"),  # 10 % above
        run | dict(solver="cuopt", seed=2, cost=7542, wall=2.5, gpu="GTX 1650, 4096"),  # later than 2 x 1 s
        dict(solver="cuopt", name="pla85900", cities=85900, budget=1, seed=1, load=0.5, failed="host RAM"),
        dict(solver="cuopt", name="d18512", cities=18512, budget=1, seed=1, load=0.5, cost=700000, wall=30.0, gpu="GTX 1650, 4096"),
    ]
    file = tmp_path / "runs.jsonl"
    file.write_text("".join(json.dumps(line) + "\n" for line in lines))
    report(file)
    text = capsys.readouterr().out
    assert "| berlin52 | 52 | 1 | 0.00 (0.00) | 10.00 (10.00), 1 without tour |" in text
    assert "| pla85900 | 85,900 | 1 | - | no tour (host RAM) |" in text
    assert "- pla85900 (85,900 cities): host RAM" in text
    assert "- d18512 (18,512 cities): time" in text
    assert "- berlin52" not in text
    assert "GTX 1650, 4096" in text


def test_solve_runs_where_cuopt_does_not_fit_and_reused_runs_are_not_repeated(tmp_path, monkeypatch, capsys):
    import cuopt_compare as c

    file = tmp_path / "runs.jsonl"
    reused = dict(solver="solve", name="pla85900", budget=10, seed=1, cities=85900, load=4.0, cost=142560386, wall=10.0)
    file.write_text(json.dumps(reused | {"from": "ticket 20"}) + "\n")
    calls = []

    def measure(solver, name, budget, seed, folder):
        calls.append((solver, budget, seed))
        result = dict(solver=solver, name=name, budget=budget, seed=seed, cities=85900, load=0.5)
        return result | ({"failed": "host RAM"} if solver == "cuopt" else {"cost": 142560386, "wall": budget})

    monkeypatch.setattr(c, "measure", measure)
    monkeypatch.setattr(c, "gpu", lambda query: "0")
    monkeypatch.setattr(c, "NAMES", ["pla85900"])
    monkeypatch.setattr(c, "BUDGETS", [1, 10])
    monkeypatch.setattr(c, "SEEDS", [1, 2])
    monkeypatch.setattr(c.crossing, "LIB_RUN", file)
    monkeypatch.setattr(c.crossing, "LOCKS", [tmp_path / "lock"])
    c.run(file, False)
    assert calls == [("cuopt", 1, 1), ("solve", 1, 1), ("solve", 1, 2)]
    text = capsys.readouterr().out
    assert "| pla85900 | 85,900 | 10 | 0.12 (0.12)* | - |" in text
    assert "* reused from ticket 20, one seed" in text
