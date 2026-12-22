"""Circuit-like tuning instance (ticket 13): circuit.py N SEED > FILE.tsp
Pins on a small whole-number grid, in short rows and columns with pitch 1 to 3, in blocks with empty space between."""
import random, sys
n, seed = int(sys.argv[1]), int(sys.argv[2])
r = random.Random(seed)
w = round((24 * n) ** .5 * 1.25); h = round(24 * n / w)  # xmc10150: 599 x 402 for 10,150 pins
pts = set()
cells = [(r.randrange(w), r.randrange(h), r.randint(15, 60), r.randint(10, 40), r.random() < .5) for _ in range(max(6, n // 60))]
while len(pts) < n:
    x0, y0, bw, bh, flat = r.choice(cells)
    x, y = x0 + r.randrange(bw), y0 + r.randrange(0, bh, 2)
    pitch = r.choice((1, 1, 1, 2, 2, 3))
    m = min(40, int(r.expovariate(1 / 7)) + 1)
    for i in range(m):
        p = (x + i * pitch, y) if flat else (x, y + i * pitch)
        if p[0] < w and p[1] < h and len(pts) < n: pts.add(p)
print(f"NAME : V{n}.{seed}\nTYPE : TSP\nDIMENSION : {n}\nEDGE_WEIGHT_TYPE : EUC_2D\nNODE_COORD_SECTION")
pts = sorted(pts); r.shuffle(pts)
for i, p in enumerate(pts, 1): print(i, *p)
print("EOF")
