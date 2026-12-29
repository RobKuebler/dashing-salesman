"""Matrices from the cities of a TSPLIB file, for ticket 09, in the format of bench.py ("N S" or "N A", then N rows).

    uv run --no-project --with numpy matrices.py symmetric FILE.tsp > OUT.mat
    uv run --no-project --with numpy matrices.py roads FILE.tsp SEED > OUT.mat

`symmetric` keeps the distances. `roads` makes every way up to 20% longer than the straight line, each direction on its
own, like streets with detours and one-way sections. So clusters stay clusters, which no generator of asymmetric
instances here has.
"""
import sys
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent.parent / "tsp-solver/bench"))
import bench


def roads(xy, seed):
    straight = np.hypot(*(xy[:, None] - xy[None]).transpose(2, 0, 1))
    return np.rint(straight * (1 + 0.2 * np.random.default_rng(seed).random(straight.shape))).astype(np.int64)


def main():
    kind, file, *seed = sys.argv[1:]
    bench.INST = Path(file).resolve().parent
    xy, metric = bench.load(Path(file).stem)
    matrix = {"symmetric": lambda: bench.full_matrix(xy, metric, np.int64), "roads": lambda: roads(xy, *map(int, seed))}[kind]()
    print(len(matrix), "S" if kind == "symmetric" else "A")
    np.savetxt(sys.stdout, matrix, fmt="%d")


if __name__ == "__main__":
    main()
