"""python3 test_compare.py (needs numpy)"""
from compare import paired


def run(solver, instance, seed, cost):
    return dict(solver=solver, instance=instance, mode="tour", budget=1, seed=seed, cost=cost)


# new is 1% and 3% dearer than proto on two instances; the third pair has a failed run and does not count
runs = [run("proto", "C9-1", 1, 100), run("new", "C9-1", 1, 101), run("proto", "C9-2", 1, 200), run("new", "C9-2", 1, 206),
        run("proto", "C9-3", 1, 100), dict(run("new", "C9-3", 1, 0), cost=None)]
(row,) = paired(runs, "new", "proto")
assert row["pairs"] == 2 and row["worse"] == 2 and row["failed"] == 1
assert abs(row["mean"] - 2.0) < 1e-9 and abs(row["error"] - 1.0) < 1e-9
print("ok")
