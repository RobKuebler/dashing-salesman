"""TSPLIB file with a symmetric matrix, rewritten as our .mat ("N S", then N full rows): matrix.py IN.tsp > OUT.mat"""
import re, sys
from pathlib import Path

text = Path(sys.argv[1]).read_text()
n = int(re.search(r"DIMENSION\s*:\s*(\d+)", text)[1])
fmt = re.search(r"EDGE_WEIGHT_FORMAT\s*:\s*(\w+)", text)[1]
cols = {"FULL_MATRIX": lambda i: range(n), "LOWER_DIAG_ROW": lambda i: range(i + 1),
        "UPPER_DIAG_ROW": lambda i: range(i, n), "UPPER_ROW": lambda i: range(i + 1, n)}[fmt]
cells = [(i, j) for i in range(n) for j in cols(i)]
# Other sections or EOF may follow the numbers.
v = re.match(r"[\d\s]*", text.split("EDGE_WEIGHT_SECTION")[1])[0].split()
assert len(v) == len(cells), (len(v), len(cells))
m = [["0"] * n for _ in range(n)]
for (i, j), x in zip(cells, v):
    m[i][j] = m[j][i] = str(int(x))
print(n, "S")
for r in m: print(*r)
