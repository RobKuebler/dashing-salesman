"""Ticket 30: the driving times between all German municipalities, from a local OSRM.

    python3 -I germany.py prepare WORK through|all     (the road network, once; about 20 minutes)
    python3 -I germany.py matrix WORK RESULTS_FOLDER   (needs numpy, so the python of bench/work/venv)

WORK holds, not in git: osm/germany-latest.osm.pbf (https://download.geofabrik.de/europe/germany.html, OpenStreetMap,
ODbL) and list/gemeinden.xlsx (Destatis, Gemeindeverzeichnis AuszugGV of 31.12.2025, free to use with the source named:
https://www.destatis.de/DE/Themen/Laender-Regionen/Regionales/Gemeindeverzeichnis/). Needs podman and osmium-tool
(program in $OSMIUM if it is not on the PATH). Memory limit of each step in $MEMORY, 6G by default.

A municipality is the point Destatis gives as its centre, on the road next to it. `through` roads are motorways down to
unclassified roads, `all` adds residential and service roads; both keep car ferries and car trains. With `through`, all
streets near their terminals are added, as the way to a ferry is mostly a residential or service road. Left out, and
listed in the results: places that routing moves more than FAR to a road (islands without a car ferry end up on the
mainland coast like that), and places without a way to and from Berlin.
"""
import json
import os
import shutil
import subprocess
import sys
import time
import urllib.request
import zipfile
from pathlib import Path
from xml.etree import ElementTree

IMAGE = "ghcr.io/project-osrm/osrm-backend@sha256:641770fc71eb46209353a547143b13237bb63bd984cc38ddaa20f6c666bda8dd"
THROUGH = [way + link for way in ("motorway", "trunk", "primary", "secondary", "tertiary") for link in ("", "_link")] + ["unclassified"]
STREETS = {"through": THROUGH, "all": THROUGH + ["residential", "living_street", "service", "road"]}
FAR = 3000  # meters
CELL = 0.02  # degrees, about 2 km: streets are added in the 3 x 3 cells around a terminal
PORT = 5077
MEMORY = os.environ.get("MEMORY", "6G")
NS = "{http://schemas.openxmlformats.org/spreadsheetml/2006/main}"


def municipalities(file):
    """(regional key, name, longitude, latitude) of each, without the areas that belong to no municipality."""
    with zipfile.ZipFile(file) as book:
        shared = ["".join(t.text or "" for t in item.iter(NS + "t"))
                  for item in ElementTree.fromstring(book.read("xl/sharedStrings.xml"))]
        sheet = ElementTree.fromstring(book.read("xl/worksheets/sheet2.xml"))
    out = []
    for row in sheet.iter(NS + "row"):
        cells = {}
        for cell in row:
            value = cell.find(NS + "v")
            if value is not None:
                cells[cell.get("r").rstrip("0123456789")] = shared[int(value.text)] if cell.get("t") == "s" else value.text
        # 60 is a municipality's row; 65 and 66 are unincorporated areas.
        if cells.get("A") == "60" and cells.get("B") not in ("65", "66"):
            key = "".join(cells[column] for column in "CDEFG")
            out.append((key, cells["H"], *(float(cells[column].replace(",", ".")) for column in "OP")))
    return out


def left_out(snapped, there, back, far=FAR):
    """{city: why}, from the meters routing moves them to a road and the times from and to the hub (None: no way)."""
    out = {}
    for city, (meters, a, b) in enumerate(zip(snapped, there, back)):
        if meters > far:
            out[city] = f"{meters / 1000:.1f} km from the next road by car"
        elif a is None or b is None:
            out[city] = "no way by car"
    return out


def cells_around(points):
    """The 3 x 3 grid cells around each point, each once, as a GeoJSON geometry."""
    cells = {(int(lon // CELL) + x, int(lat // CELL) + y) for lon, lat in points for x in (-1, 0, 1) for y in (-1, 0, 1)}
    gap = 1e-7  # polygons of one multipolygon must not touch
    return {"type": "MultiPolygon", "coordinates": [
        [[[x * CELL + a, y * CELL + b] for a, b in ((gap, gap), (CELL - gap, gap), (CELL - gap, CELL - gap), (gap, CELL - gap), (gap, gap))]]
        for x, y in sorted(cells)]}


def seconds(durations):
    import numpy as np

    out = np.array(durations, dtype=float)  # None becomes nan
    if np.isnan(out).any():
        raise ValueError("no way between two places")
    return np.rint(out).astype(np.int64)


def matrix_of(coordinates, get, block=500):
    """get(points, sources) gives the times from the first `sources` points to the others."""
    import numpy as np

    n = len(coordinates)
    out = np.empty((n, n), dtype=np.int64)
    for a in range(0, n, block):
        for b in range(0, n, block):
            sources = coordinates[a : a + block]
            out[a : a + block, b : b + block] = seconds(get(sources + coordinates[b : b + block], len(sources)))
        print(f"{min(a + block, n)} of {n} rows", file=sys.stderr, flush=True)
    np.fill_diagonal(out, 0)
    return out


def write_matrix(file, matrix):
    """The format of bench.py. Row by row: all at once needs several GB at 11,000."""
    with open(file, "w") as out:
        out.write(f"{len(matrix)} A\n")
        for row in matrix:
            out.write(" ".join(map(str, row.tolist())) + "\n")


def load(file):
    """As bench.load for a matrix, without one Python string per entry."""
    import numpy as np

    with open(file) as text:
        n = int(text.readline().split()[0])
        matrix = np.fromfile(text, dtype=np.int64, sep=" ").reshape(n, n)
    np.fill_diagonal(matrix, 0)
    return matrix, "ATSP"


def converted(costs, largest=65535, strong=False):
    """The rows of asymmetric.convert(costs, largest, strong), one at a time: at 22,000 it needs 4 GB at once."""
    import numpy as np

    n = len(costs)
    top = int(costs.max())  # the diagonal is zero
    scaled = min(top, largest // 6 if strong else (largest - 1) // 3)
    far = 6 * scaled if strong else 3 * scaled + 1
    for i in range(2 * n):
        row = np.full(2 * n, far, dtype=np.int64)
        city = i % n
        arcs = 2 * scaled + np.rint((costs[:, city] if i < n else costs[city]) * (scaled / top)).astype(np.int64)
        row[slice(n, None) if i < n else slice(n)] = arcs
        row[i] = row[(i + n) % (2 * n)] = 0
        yield row


def ask(path):
    with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/{path}") as answer:
        return json.load(answer)


def table(points, sources):
    """OSRM's table from the first `sources` points to the others: "durations" has None where there is no way."""
    where = ";".join(f"{lon:.6f},{lat:.6f}" for lon, lat in points)
    first = ";".join(map(str, range(sources)))
    rest = ";".join(map(str, range(sources, len(points))))
    return ask(f"table/v1/driving/{where}?sources={first}&destinations={rest}")


def unreachable(points, hub, block=500):
    """left_out for these points and this hub."""
    snapped, there, back = [], [], []  # snapped: how far routing moves the point, not how far the next road is
    for at in range(0, len(points), block):
        some = points[at : at + block]
        answer = table([hub, *some], 1)
        snapped += [end["distance"] for end in answer["destinations"]]
        there += answer["durations"][0]
        back += [row[0] for row in table([*some, hub], len(some))["durations"]]
    return left_out(snapped, there, back)


def container(data, name, command, *options):
    return ["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={MEMORY}", "-p", "MemorySwapMax=0",
            "podman", "run", "--rm", "--name", name, f"--memory={MEMORY}", f"--memory-swap={MEMORY}",
            *options, "-v", f"{data}:/data:Z", IMAGE, *command]


def prepare(work, streets):
    roads = work / "roads" / streets
    roads.mkdir(parents=True, exist_ok=True)
    program = os.environ.get("OSMIUM") or shutil.which("osmium")

    def osmium(*arguments):
        subprocess.run(["systemd-run", "--user", "--scope", "-q", "-p", f"MemoryMax={MEMORY}", "-p", "MemorySwapMax=0",
                        program, *map(str, arguments)], check=True)

    def filtered(ways, out):
        osmium("tags-filter", "--overwrite", "-o", out, work / "osm/germany-latest.osm.pbf",
               f"w/highway={','.join(STREETS[ways])}", "w/route=ferry,shuttle_train", "r/type=restriction")

    filtered(streets, roads / "roads.osm.pbf")
    if streets == "through":
        parts = work / "roads/parts"
        parts.mkdir(exist_ok=True)
        osmium("tags-filter", "--overwrite", "-o", parts / "ferries.osm.pbf", work / "osm/germany-latest.osm.pbf",
               "w/route=ferry,shuttle_train")
        osmium("export", "--overwrite", "--geometry-types=linestring", "-f", "geojsonseq", "-o", parts / "ferries.geojsonseq",
               parts / "ferries.osm.pbf")
        lines = [json.loads(line.strip("\x1e\n"))["geometry"]["coordinates"] for line in open(parts / "ferries.geojsonseq")]
        around = cells_around([line[end] for line in lines for end in (0, -1)])
        (parts / "terminals.geojson").write_text(json.dumps({"type": "Feature", "properties": {}, "geometry": around}))
        filtered("all", parts / "streets.osm.pbf")
        osmium("extract", "--overwrite", "-p", parts / "terminals.geojson", "-o", parts / "terminals.osm.pbf", parts / "streets.osm.pbf")
        osmium("merge", "--overwrite", "-o", parts / "merged.osm.pbf", roads / "roads.osm.pbf", parts / "terminals.osm.pbf")
        (parts / "merged.osm.pbf").replace(roads / "roads.osm.pbf")
    for step in (["osrm-extract", "-p", "/opt/car.lua", "/data/roads.osm.pbf"], ["osrm-contract", "/data/roads.osrm"]):
        print(" ".join(step), flush=True)
        subprocess.run(container(roads, "t30-prepare", step), check=True)


def fetch(work, results):
    import numpy as np

    roads = min((work / "roads").glob("*/roads.osrm.hsgr")).parent  # all streets if they were prepared
    every = municipalities(work / "list/gemeinden.xlsx")
    serve = ["osrm-routed", "--max-table-size", "1000000", "-i", "0.0.0.0", "/data/roads.osrm"]
    server = subprocess.Popen(container(roads, "t30-routed", serve, "-p", f"127.0.0.1:{PORT}:5000"), stdout=subprocess.DEVNULL)
    try:
        for _ in range(300):
            try:
                ask("nearest/v1/driving/13.4,52.52")
                break
            except OSError:
                time.sleep(1)
        coordinates = [one[2:] for one in every]
        hub = next(city for city, one in enumerate(every) if one[0].startswith("11"))  # Berlin
        out = unreachable(coordinates, coordinates[hub])
        kept = [city for city in range(len(every)) if city not in out]
        print(f"{len(every)} municipalities, {len(out)} left out, {len(kept)} kept", flush=True)
        (results / "germany30-left-out.tsv").write_text(
            "".join(f"{every[city][0]}\t{every[city][1]}\t{why}\n" for city, why in sorted(out.items())))
        folder = work / "matrix"
        folder.mkdir(exist_ok=True)
        places = [coordinates[city] for city in kept]
        # The second one is for LKH's settings and is not measured: every place moved by up to about 3 km.
        moved = (np.array(places) + np.random.default_rng(30).uniform(-0.03, 0.03, (len(places), 2))).tolist()
        gone = unreachable(moved, coordinates[hub])
        moved = [point for city, point in enumerate(moved) if city not in gone]
        print(f"tuning instance: {len(moved)} places", flush=True)
        for name, points in (("germany", places), ("germany-tune", moved)):
            matrix = matrix_of(points, lambda some, sources: table(some, sources)["durations"])
            write_matrix(folder / f"{name}.mat", matrix)
            print(f"{name}: {len(matrix)} places, longest time {matrix.max()} s, "
                  f"{(matrix != matrix.T).mean():.1%} of entries differ by direction", flush=True)
    finally:
        subprocess.run(["podman", "stop", "-t", "2", "t30-routed"], capture_output=True)
        server.wait()


if __name__ == "__main__":
    what, folder, last = sys.argv[1:]
    if what == "prepare":
        prepare(Path(folder).resolve(), last)
    elif what == "matrix":
        fetch(Path(folder).resolve(), Path(last).resolve())
    else:
        sys.exit(__doc__)
