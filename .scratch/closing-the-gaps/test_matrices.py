"""uv run --no-project --with numpy --with pytest pytest -q test_matrices.py"""
import subprocess, sys

import matrices

SQUARE = "TYPE : TSP\nEDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION\n1 0 0\n2 1000 0\n3 1000 1000\n4 0 1000\nEOF\n"


def make(tmp_path, *arguments):
    file = tmp_path / "Q4.tsp"
    file.write_text(SQUARE)
    kind, *seed = arguments
    lines = subprocess.run([sys.executable, matrices.__file__, kind, file, *seed], capture_output=True, text=True, check=True).stdout.splitlines()
    return lines[0], [[int(cost) for cost in line.split()] for line in lines[1:]]


def test_a_symmetric_matrix_holds_the_rounded_distances(tmp_path):
    assert make(tmp_path, "symmetric") == ("4 S", [[0, 1000, 1414, 1000], [1000, 0, 1000, 1414], [1414, 1000, 0, 1000], [1000, 1414, 1000, 0]])


def test_roads_are_up_to_a_fifth_longer_and_differ_by_direction(tmp_path):
    header, rows = make(tmp_path, "roads", "1")
    assert header == "4 A"
    straight = make(tmp_path, "symmetric")[1]
    pairs = [(a, b) for a in range(4) for b in range(4) if a != b]
    assert all(straight[a][b] <= rows[a][b] <= 1.2 * straight[a][b] + 1 for a, b in pairs)
    assert any(rows[a][b] != rows[b][a] for a, b in pairs)
    assert make(tmp_path, "roads", "1")[1] == rows != make(tmp_path, "roads", "2")[1]
