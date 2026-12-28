"""fast-tsp on several threads: fast_tsp_cores.py INSTANCE.tsp BUDGET SEED OUT THREADS

It only takes whole distances up to 65,535. Larger instances are scaled down to that, so it sees rounded distances.
measure.py scores the tour with the real ones. The time for building the matrix does not count.
"""
import resource, sys, time
from pathlib import Path

import numpy as np

sys.path.append(str(Path(__file__).resolve().parent.parent / "tsp-solver/bench"))
import bench

LARGEST = np.iinfo(np.uint16).max


def matrix(data, metric):
    """The distances as fast-tsp takes them."""
    # No distance is larger than the diagonal of the box around all cities. One more for rounding up.
    scale = min(1, LARGEST / (np.hypot(*np.ptp(data, axis=0)) + 1))
    if scale == 1:
        return bench.full_matrix(data, metric, np.uint16)
    small = np.empty((len(data), len(data)), dtype=np.uint16)
    for row, city in zip(small, data):
        row[:] = np.rint(scale * np.hypot(*(data - city).T))
    return small


def main():
    import fast_tsp
    file, budget, seed, out, threads = Path(sys.argv[1]), float(sys.argv[2]), int(sys.argv[3]), sys.argv[4], int(sys.argv[5])
    bench.INST = file.parent
    data, metric = bench.load(file.stem)
    distances = matrix(data, metric)
    began = time.perf_counter()
    tour = fast_tsp.find_tour(distances, duration_seconds=budget, max_threads=threads, seed=seed)
    wall = time.perf_counter() - began
    # The peak includes Python and the matrix.
    print(f"n={len(data)} wall={wall:.3f} VmHWM:{resource.getrusage(resource.RUSAGE_SELF).ru_maxrss}kB", file=sys.stderr)
    Path(out).write_text(" ".join(map(str, tour)))


if __name__ == "__main__":
    main()
