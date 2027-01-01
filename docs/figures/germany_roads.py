"""Draws the map of germany-roads.md and the small picture of the READMEs: ticket 30's tour by car through all German municipalities, along the roads.

    python3 docs/figures/germany_roads.py WORK       (needs numpy, matplotlib, podman and the WORK of .scratch/closing-the-gaps/germany.py)

data/germany_roads_tour.txt is solve's tour of the driving-time matrix (60 s), as indices into the municipalities that were
kept. The line follows the roads of a local OSRM and is simplified so that the file stays small.
"""

import json
import subprocess
import sys
import time
from pathlib import Path

import matplotlib
import numpy as np

DOCS = Path(__file__).resolve().parent.parent
sys.path[:0] = [str(DOCS / "data"), str(DOCS.parent / ".scratch/closing-the-gaps")]
import germany
from tour_map import save_map


def simplified(line, tolerance):
    """Douglas-Peucker: the points that a straight line would miss by more than the tolerance (degrees)."""
    keep = np.zeros(len(line), bool)
    keep[[0, -1]] = True
    todo = [(0, len(line) - 1)]
    while todo:
        a, b = todo.pop()
        if b - a < 2:
            continue
        way, rest = line[b] - line[a], line[a + 1 : b] - line[a]
        along = np.clip(rest @ way / (way @ way or 1), 0, 1)
        off = np.hypot(*(rest - along[:, None] * way).T)
        i = int(off.argmax())
        if off[i] > tolerance:
            middle = a + 1 + i
            keep[middle] = True
            todo += [(a, middle), (middle, b)]
    return line[keep]


assert simplified(np.array([[0.0, 0], [1, 0.001], [2, 0], [3, 1]]), 0.01).tolist() == [[0, 0], [2, 0], [3, 1]]

work = Path(sys.argv[1]).resolve()
every = germany.municipalities(work / "list/gemeinden.xlsx")
left_out = DOCS.parent / ".scratch/closing-the-gaps/results/germany30-left-out.tsv"
gone = {row.split("\t")[0] for row in left_out.read_text(encoding="utf-8").splitlines()}
places = [one for one in every if one[0] not in gone]
order = [int(city) for city in (DOCS / "data/germany_roads_tour.txt").read_text().split()]
assert sorted(order) == list(range(len(places)))
stops = [places[city] for city in order + order[:1]]

server = subprocess.Popen(
    germany.container(work / "roads/through", "t31-routed", ["osrm-routed", "-i", "0.0.0.0", "/data/roads.osrm"],
                      "-p", f"127.0.0.1:{germany.PORT}:5000"),
    stdout=subprocess.DEVNULL,
)
try:
    for _ in range(300):
        try:
            germany.ask("nearest/v1/driving/13.4,52.52")
            break
        except OSError:
            time.sleep(1)
    road, meters, seconds = [], 0, 0
    for at in range(0, len(stops) - 1, 100):  # each request starts where the last one ended
        where = ";".join(f"{lon:.6f},{lat:.6f}" for _, _, lon, lat in stops[at : at + 101])
        route = germany.ask(f"route/v1/driving/{where}?overview=full&geometries=geojson&continue_straight=false")["routes"][0]
        road += route["geometry"]["coordinates"]
        meters += route["distance"]
        seconds += route["duration"]
finally:
    subprocess.run(["podman", "stop", "-t", "2", "t31-routed"], capture_output=True)
    server.wait()

road = np.array(road)
tolerance = 0.0002
while True:
    line = np.round(simplified(road, tolerance)[:, ::-1], 5).tolist()
    if len(json.dumps(line, separators=(",", ":"))) <= 2_500_000:
        break
    tolerance *= 1.5
print(f"{len(places)} municipalities, {meters / 1000:,.0f} km, {seconds / 3600:,.0f} h, {len(road)} -> {len(line)} points")

points = [[round(lat, 5), round(lon, 5), name] for _, name, lon, lat in stops[:-1]]
save_map(DOCS / "_static/germany-roads-map.html", line, points, DOCS / "data/borders.json",
         "roads: OpenStreetMap (ODbL), OSRM | places: Destatis")

matplotlib.use("Agg")
import matplotlib.pyplot as plt

figure, ax = plt.subplots(figsize=(4, 5))
for feature in json.loads((DOCS / "data/borders.json").read_text(encoding="utf-8"))["features"]:
    shape = feature["geometry"]
    for polygon in shape["coordinates"] if shape["type"] == "MultiPolygon" else [shape["coordinates"]]:
        ax.fill(*np.array(polygon[0]).T, facecolor="#f5f3ee", edgecolor="#999", linewidth=0.6)
ax.plot(*np.array(line)[:, ::-1].T, color="#257de0", linewidth=0.25)
ax.set_xlim(5.5, 15.4)
ax.set_ylim(47.1, 55.2)
ax.set_aspect(1 / np.cos(np.radians(51)))
ax.axis("off")
figure.savefig(DOCS / "_static/germany-roads.png", dpi=150, bbox_inches="tight", pad_inches=0, facecolor="#cfe3f0")
