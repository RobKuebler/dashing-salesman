"""uv run --no-project --with numpy --with pytest pytest -q test_eax_compare.py  (builds GA-EAX: nothing may be measuring)"""
import random
import subprocess
import time

import pytest

import eax_compare as eax


def instance(folder, cities, metric="EUC_2D"):
    random.seed(cities)
    lines = [f"{i} {random.uniform(0, 1000):.3f} {random.uniform(0, 1000):.3f}" for i in range(1, cities + 1)]
    file = folder / f"T{cities}.tsp"
    head = [f"NAME : T{cities}", "TYPE : TSP", f"DIMENSION : {cities}", f"EDGE_WEIGHT_TYPE : {metric}", "NODE_COORD_SECTION"]
    file.write_text("\n".join(head + lines + ["EOF", ""]))
    return file


@pytest.fixture(scope="module")
def binaries(tmp_path_factory):
    folder = tmp_path_factory.mktemp("eax")
    eax.build_eax(folder)
    return folder


@pytest.mark.parametrize("version,metric", [("normal", "EUC_2D"), ("normal", "CEIL_2D"), ("large", "EUC_2D"), ("large-ceil", "CEIL_2D")])
def test_a_tour_is_there_while_ga_eax_still_runs(binaries, tmp_path, version, metric):
    file = instance(tmp_path, 3000, metric)
    eax.bench.INST = tmp_path
    process = eax.start_eax(binaries / version, file, 300, 30, seed=7, core=0, folder=tmp_path)
    try:
        time.sleep(4)  # far too short for the whole run
        assert process.poll() is None
        text = (tmp_path / "tour7").read_text()
    finally:
        process.kill()
        process.wait()
    length = int(text.split()[1])
    assert eax.cost_of_eax(eax.bench.load(file.stem), text) == length  # its own length, by its own metric


def test_every_checkpoint_has_a_cost_and_finished_runs_are_not_repeated(binaries, tmp_path):
    file = instance(tmp_path, 200)
    results = tmp_path / "r.jsonl"
    plan = [("eax 30/10", file, 1, [1, 2])]
    for _ in range(2):
        eax.run(results, plan, binaries)
    (record,) = eax.crossing.read(results)
    assert record["version"] == "normal" and record["died"] == []
    assert record["costs"]["1"] >= record["costs"]["2"] > 0


def test_the_best_setting_counts_at_each_time():
    def record(solver, costs, name="pcb3038", seed=1):
        return dict(solver=solver, name=name, seed=seed, costs=costs)

    best = eax.bench.REF["pcb3038"]
    records = [record("eax 30/10", {"1": None, "10": best * 2}), record("eax 300/30", {"1": best * 3, "10": best * 3}),
               record("solve", {"1": best}), record("solve", {"10": best})]
    text = eax.table(records)
    assert "| pcb3038 | 1 s | 0.000 | 200.000 (300/30) | - | no tour | - | 200.000 |" in text
    assert "| pcb3038 | 10 s | 0.000 | 100.000 (30/10) | - | 100.000 | - | 200.000 |" in text


def test_the_little_memory_version_is_used_where_four_copies_do_not_fit():
    assert eax.version_for(3038, "EUC_2D", available=8 * 2**30) == "normal"
    assert eax.version_for(18512, "EUC_2D", available=8 * 2**30) == "large"  # 4 times 2.7 GB
    assert eax.version_for(85900, "CEIL_2D", available=64 * 2**30) == "large-ceil"  # over the limit of one copy


def test_a_failed_run_is_written_down_and_tried_again(tmp_path):
    results, file = tmp_path / "r.jsonl", tmp_path / "missing.tsp"
    for _ in range(2):
        eax.run(results, [("solve", file, 1, [1])])
    assert [("error" in r, "costs" in r) for r in eax.crossing.read(results)] == [(True, False)] * 2
