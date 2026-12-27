"""uv run --no-project --with numpy --with pytest pytest -q test_measure.py"""
import fcntl, json, subprocess, sys, time

import measure

SQUARE = "TYPE : TSP\nEDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION\n1 0 0\n2 10 0\n3 10 10\n4 0 10\nEOF\n"


def runs(costs):
    """costs: (variant, instance, cost per seed)"""
    return [dict(variant=v, instance=i, budget=10, seed=s, cost=c)
            for v, i, per_seed in costs for s, c in enumerate(per_seed, 1)]


def test_a_variant_is_compared_with_the_first_one_on_each_instance():
    table = measure.compare(runs([("base", "E1", [100, 100]), ("new", "E1", [99, 100]),
                                  ("base", "E2", [200, 200]), ("new", "E2", [203, 200])]), "base")
    group = table["E", 10, "new"]
    assert [round(x, 6) for x in group["differences"]] == [-0.5, 0.75]  # percent, by hand
    assert round(group["mean"], 6) == 0.125 and round(group["median"], 6) == 0.125
    assert round(group["error"], 6) == 0.625  # standard deviation 0.8838835 / sqrt(2)


def test_seeds_that_only_one_side_has_do_not_count():
    table = measure.compare(runs([("base", "E1", [100, 100]), ("new", "E1", [99])]), "base")
    assert [round(x, 6) for x in table["E", 10, "new"]["differences"]] == [-1.0]


def start(tmp_path, order, *more):
    (tmp_path / "Q4.tsp").write_text(SQUARE)
    count = f"echo run >> {tmp_path}/count; echo {order} > {{out}}"
    return subprocess.Popen(
        [sys.executable, measure.__file__, "--results", tmp_path / "r.jsonl", "--budget", "1", "--seeds", "1-2",
         "--locks", tmp_path / "lock", "--variant", f"base=sh -c '{count}'", *more, tmp_path / "Q4.tsp"],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True)


def test_every_run_is_scored_and_finished_runs_are_not_repeated(tmp_path):
    for _ in range(2):
        p = start(tmp_path, "0 1 2 3")
        assert p.wait(60) == 0, p.stdout.read()
    records = [json.loads(line) for line in (tmp_path / "r.jsonl").read_text().splitlines()]
    assert [(r["variant"], r["instance"], r["seed"], r["cost"]) for r in records] == [("base", "Q4", 1, 40), ("base", "Q4", 2, 40)]
    assert (tmp_path / "count").read_text() == "run\n" * 2


def test_an_invalid_tour_stops_the_measurement(tmp_path):
    p = start(tmp_path, "0 1 2 2")
    assert p.wait(60) != 0 and "not a valid tour" in p.stdout.read()


def test_no_run_begins_while_something_else_holds_a_lock(tmp_path):
    with open(tmp_path / "lock", "w") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        p = start(tmp_path, "0 1 2 3")
        time.sleep(2)
        assert p.poll() is None and not (tmp_path / "count").exists()
    assert p.wait(60) == 0 and (tmp_path / "count").exists()


def test_a_path_is_scored_without_the_way_back(tmp_path):
    p = start(tmp_path, "1 0 3 2", "--mode", "free")
    assert p.wait(60) == 0, p.stdout.read()
    records = [json.loads(line) for line in (tmp_path / "r.jsonl").read_text().splitlines()]
    assert [r["cost"] for r in records] == [30, 30]  # three sides of the square


def test_a_path_with_the_wrong_ends_stops_the_measurement(tmp_path):
    p = start(tmp_path, "1 0 3 2", "--mode", "start")
    assert p.wait(60) != 0 and "does not start at the first city" in p.stdout.read()
