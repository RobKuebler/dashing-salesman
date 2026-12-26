"""uv run --no-project --with pytest pytest -q test_circuit.py"""
import collections, hashlib, math, subprocess, sys
from pathlib import Path

import pytest


def circuit(*args):
    return subprocess.run([sys.executable, Path(__file__).with_name("circuit.py"), *map(str, args)],
                          capture_output=True, text=True, check=True).stdout


def groups_apart(text, reach):
    """How many groups of pins there are if everything closer than reach belongs together."""
    pins = [tuple(map(int, line.split()[1:])) for line in text.splitlines() if line[0].isdigit()]
    boxes = {}
    for p in pins:
        boxes.setdefault((p[0] // reach, p[1] // reach), []).append(p)
    left, groups = set(pins), 0
    while left:
        groups += 1
        queue = [left.pop()]
        while queue:
            x, y = queue.pop()
            for bx in range(x // reach - 1, x // reach + 2):
                for by in range(y // reach - 1, y // reach + 2):
                    near = [q for q in boxes.get((bx, by), ()) if q in left and (q[0] - x) ** 2 + (q[1] - y) ** 2 < reach ** 2]
                    left.difference_update(near)
                    queue += near
    return groups, len(pins)


def test_the_circuits_of_earlier_measurements_stay_the_same():
    assert hashlib.sha256(circuit(1000, 1).encode()).hexdigest() == "4bc6fe0dde1f88cbaceced3c70457ccfdddd5566982e6752c2fd3d86162ed21e"
    assert hashlib.sha256(circuit(10000, 11).encode()).hexdigest() == "3bbbfb5f408b35b9ac5932447f378c91033b810118010dacbed60399075b3849"


# A mean edge is about 3 long here and a long edge about 5 of them longer than its neighbours.
@pytest.mark.parametrize("n, islands", [(3000, 1), (3000, 4), (10000, 9)])
def test_only_the_islands_lie_far_from_the_rest(n, islands):
    for seed in range(1, 6):
        assert groups_apart(circuit(n, seed, islands), 14) == (islands + 1, n)


def test_on_a_grid_most_tour_edges_are_equally_long():
    for seed in (1, 2, 3):
        pins = [tuple(map(int, line.split()[1:])) for line in circuit(2000, seed, "grid").splitlines()[5:-1]]
        assert len(set(pins)) == 2000
        # A tour uses two edges per pin, so the second nearest neighbour counts.
        second = collections.Counter(sorted(math.dist(p, q) for q in pins if q is not p)[1] for p in pins)
        distance, times = second.most_common(1)[0]
        assert distance == 10
        assert 0.75 * len(pins) < times < 0.99 * len(pins)
