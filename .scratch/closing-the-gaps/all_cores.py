"""The library with its default number of threads: all_cores.py INSTANCE.tsp BUDGET SEED OUT"""
import sys
from pathlib import Path

sys.path.append(str(Path(__file__).resolve().parent.parent / "tsp-solver/bench"))
import bench, gate
import dashing_salesman as ds

file, budget, seed, out = Path(sys.argv[1]), float(sys.argv[2]), int(sys.argv[3]), sys.argv[4]
bench.INST = file.parent
data, metric = bench.load(file.stem)
order = gate.instance_of(ds, data, metric, "tour").solve(budget, seed=seed).order
Path(out).write_text(" ".join(str(int(c)) for c in order))
