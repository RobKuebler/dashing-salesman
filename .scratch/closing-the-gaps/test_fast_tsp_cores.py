"""uv run --no-project --with numpy --with pytest pytest -q test_fast_tsp_cores.py"""
import numpy as np

from fast_tsp_cores import matrix


def test_small_distances_stay_as_they_are():
    assert matrix(np.array([(0, 0), (3, 4), (0, 4)], float), "EUC_2D").tolist() == [[0, 5, 4], [5, 0, 3], [4, 3, 0]]


def test_large_distances_are_scaled_down_and_keep_their_proportions():
    small = matrix(np.array([(0, 0), (300_000, 400_000), (0, 400_000)], float), "EUC_2D").astype(int)
    assert 65_000 < small.max() <= 65_535 and (small == small.T).all()
    assert abs(small[0, 2] / small[0, 1] - 4 / 5) < 1e-4 and abs(small[1, 2] / small[0, 1] - 3 / 5) < 1e-4
