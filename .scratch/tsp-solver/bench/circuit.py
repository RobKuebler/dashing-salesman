"""Circuit-like tuning instance (ticket 13): circuit.py N SEED [ISLANDS | grid] > FILE.tsp
Pins on a small whole-number grid, in short rows and columns with pitch 1 to 3, in blocks with empty space between.
That makes about 90 long edges with 10,000 pins. With ISLANDS, the board has no wide gaps, and only that many groups of
40 pins lie apart from it in a column. A tour then has about one long edge more than islands.
With `grid`, most pins lie side by side on a regular grid, in blocks of long full columns with some pins missing, so that
most tour edges are equally long. The rest are single columns off the grid."""
import random, sys
n, seed = int(sys.argv[1]), int(sys.argv[2])
grid = sys.argv[3:] == ["grid"]
islands = int(sys.argv[3]) if len(sys.argv) > 3 and not grid else 0
r = random.Random(seed)
w = round((24 * n) ** .5 * 1.25); h = round(24 * n / w)  # xmc10150: 599 x 402 for 10,150 pins
pts = set()
if grid:
    S = 10  # grid distance; single columns lie off the grid
    side = round(n ** .5 * 1.8)
    while len(pts) < n:
        block = r.random() < .1  # about a fifth of the pins end up in single columns
        x0, y0 = r.randrange(side), r.randrange(side)
        bw, bh = (r.randint(10, 60), r.randint(8, 25)) if block else (1, r.randint(4, 25))
        full = r.uniform(.85, 1)  # share of the block's places that have a pin
        off = 0 if block else r.randrange(1, S)
        for x in range(x0, min(side, x0 + bw)):
            for y in range(y0, min(side, y0 + bh)):
                if len(pts) < n and r.random() < full: pts.add((x * S + off, y * S))
cells = [(r.randrange(w), r.randrange(h), r.randint(15, 60), r.randint(10, 40), r.random() < .5) for _ in range(max(6, n // 60) * (4 if islands else 1))]
board = n - 40 * islands
taken = set()  # boxes of 4 x 4 with pins, only for ISLANDS
while len(pts) < board:
    x0, y0, bw, bh, flat = r.choice(cells)
    x, y = x0 + r.randrange(bw), y0 + r.randrange(0, bh, 2)
    if islands and pts and not any((x // 4 + i, y // 4 + j) in taken for i in (-1, 0, 1) for j in (-1, 0, 1)):
        continue  # too far from the pins so far
    pitch = r.choice((1, 1, 1, 2, 2, 3))
    m = min(40, int(r.expovariate(1 / 7)) + 1)
    for i in range(m):
        p = (x + i * pitch, y) if flat else (x, y + i * pitch)
        if p[0] < w and p[1] < h and len(pts) < board:
            pts.add(p)
            taken.add((p[0] // 4, p[1] // 4))
for i in range(islands):
    x, y = w + r.randint(30, 50), 45 * i
    pts |= {(x + 2 * j, y + 3 * k) for j in range(8) for k in range(5)}
print(f"NAME : V{n}.{seed}\nTYPE : TSP\nDIMENSION : {n}\nEDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION")
pts = sorted(pts); r.shuffle(pts)
for i, p in enumerate(pts, 1): print(i, *p)
print("EOF")
