# Example: a tour of Germany

Let us plan a road trip! We want to visit **every place in Germany with at least 5,000 inhabitants** and then return home. That makes 3,076 stops, so better take some days off. To keep it simple, we travel as the crow flies.

You need matplotlib for the map, and this file: {download}`germany.csv <data/germany.csv>`. The places come from [GeoNames](https://www.geonames.org/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)). Some of them are districts of larger cities.

## Read the cities

```python
import csv

import numpy as np
import dashing_salesman as ds

with open("germany.csv", encoding="utf-8") as file:
    places = list(csv.DictReader(file))

names = [place["name"] for place in places]
latitude = np.radians([float(place["latitude"]) for place in places])
longitude = np.radians([float(place["longitude"]) for place in places])
print(len(names), names[:3])  # 3076 ['Berlin', 'Hamburg', 'Munich']
```

## Flatten the earth

We cannot just use latitude and longitude as x and y, because the earth is not flat. In Germany, one degree of longitude is only about 60 to 75 km wide, while one degree of latitude is 111 km. If we ignored this, `solve` would think that east and west are farther apart than they are.

The solution is a map projection. Imagine putting a paper cone over the globe like a party hat, drawing the map on it, and then unrolling it. This is the **Lambert projection**. It is exact along two parallels, and we take the ones that are common for maps of Germany.

```python
EARTH = 6371  # radius in km


def lambert(latitude, longitude):
    south, north = np.radians([48 + 2 / 3, 53 + 2 / 3])
    stretch = lambda angle: np.tan(np.pi / 4 + angle / 2)
    cone = np.log(np.cos(south) / np.cos(north)) / np.log(stretch(north) / stretch(south))
    radius = EARTH * np.cos(south) * (stretch(south) / stretch(latitude)) ** cone / cone
    angle = cone * (longitude - np.radians(10.5))
    return np.column_stack([radius * np.sin(angle), -radius * np.cos(angle)])


xy = lambert(latitude, longitude)  # km
```

## Solve it

This is the easy part. We give `solve` five seconds and also ask for a [lower bound](guide.md#lower_bound), a length that no tour can beat.

```python
instance = ds.Instance.from_coordinates(xy)
trip = instance.solve(time_budget=5)
bound = instance.lower_bound()

print(f"{trip.cost:.0f} km")
print(f"at most {100 * (trip.cost / bound - 1):.2f}% above the shortest tour")
print(" - ".join(names[city] for city in trip.order[:5]))
```

One run printed this. Yours can differ a little, because the search depends on the clock:

```text
23857 km
at most 0.83% above the shortest tour
Berlin - Prenzlauer Berg - Friedrichshain - Fennpfuhl - Lichtenberg
```

So we know that our tour is at most 0.83% too long, without knowing the best one. The truth is probably much better, because even a perfect tour is typically 0.5 to 0.9% above this bound.

## Draw it

Numbers are nice, but we want to see something:

```python
import matplotlib.pyplot as plt

figure, ax = plt.subplots(figsize=(7, 9))
closed = np.append(trip.order, trip.order[0])  # back to the first city
ax.plot(*xy[closed].T, color="#257de0", linewidth=0.8)
ax.scatter(*xy.T, s=2, color="#191919", zorder=2)
for city in range(5):  # the file begins with the largest ones
    box = dict(color="white", alpha=0.8, pad=1)
    ax.annotate(names[city], xy[city], fontsize=11, fontweight="bold", bbox=box)
ax.set_aspect("equal")
ax.axis("off")
figure.savefig("germany.png", dpi=150, bbox_inches="tight")
```

```{image} _static/germany.png
:alt: A map of Germany made of one closed line through 3,076 places
:width: 560px
```

Germany, drawn with a single line. If you want to know how `solve` came up with this, read [how it works](solve/index.md).

## One way, please

Maybe you do not want to return, but travel from the very north to the south-east. Then set `path=True` and tell the instance where to start and end. The city numbers are the row numbers in the file.

```python
start, end = names.index("Flensburg"), names.index("Passau")
instance = ds.Instance.from_coordinates(xy, path=True, start=start, end=end)
path = instance.solve(time_budget=5)
print(names[path.order[0]], names[path.order[-1]], f"{path.cost:.0f} km")
```

```text
Flensburg Passau 23865 km
```

Surprise: this is a bit *longer* than the round trip, although we do not return! The reason is that a round trip can sweep through the country and come back on the other side. Our path has to visit everything as well, but must end up in a far corner.

## Are you sure?

`solve` finds very good tours, but it never tells you whether they are optimal. For few cities, `solve_exact` does. Let us visit the 16 state capitals:

```python
capitals = """Berlin Bremen Dresden Düsseldorf Erfurt Hamburg Hannover Kiel
Magdeburg Mainz Munich Potsdam Saarbrücken Schwerin Stuttgart Wiesbaden""".split()
rows = [names.index(name) for name in capitals]
result = ds.Instance.from_coordinates(xy[rows]).solve_exact()
print(" - ".join(capitals[city] for city in result.order))
print(f"{result.cost:.0f} km, proven optimal: {result.proven_optimal}")
```

```text
Berlin - Dresden - Erfurt - Munich - Stuttgart - Saarbrücken - Mainz - Wiesbaden - Düsseldorf - Hannover
  - Bremen - Hamburg - Kiel - Schwerin - Magdeburg - Potsdam
2258 km, proven optimal: True
```

## Bring your own distances

If the straight line on a flat map is not what you want, pass your own distances or travel times as a matrix. Everything else stays the same. Let us try it with the distances on the sphere, without the detour through the flat map:

```python
east, north = np.cos(latitude) * np.sin(longitude), np.sin(latitude)
points = np.column_stack([np.cos(latitude) * np.cos(longitude), east, north])
chords = np.linalg.norm(points[:, None] - points[None], axis=2)
costs = 2 * EARTH * np.arcsin(chords / 2)

by_matrix = ds.Instance.from_matrix(costs).solve(time_budget=5)
on_sphere = costs[trip.order, np.roll(trip.order, -1)].sum()
print(f"{by_matrix.cost:.0f} km with the matrix")
print(f"{on_sphere:.0f} km for the tour from the map")
```

```text
23870 km with the matrix
23867 km for the tour from the map
```

The two are about equally good, so flattening the earth did no harm. The projection changes distances within Germany by only about 0.1%. Prefer coordinates where you can. They need far less memory, and `solve` has [more tricks](solve/variants.md) for them.

## By car

Crows are happy now, but cars need roads. So let us drive to **every German municipality that a car can reach**, 10,743 of them, and back home. This takes 65,299 km, or 1,300 hours behind the wheel:

```{raw} html
<iframe src="_static/germany-roads-map.html" title="The tour by car through all German municipalities on a map you can zoom into"
        style="width: 100%; height: 70vh; border: 0" loading="lazy" allowfullscreen></iframe>
```

Zoom in to follow the roads. Closer in, the municipalities appear as dots, and the pointer over one shows its name. You can also <a href="_static/germany-roads-map.html">open the map on its own</a>. Eight places that you cannot reach by car are left out: Helgoland, Juist, Langeoog, Spiekeroog, Wangerooge, Baltrum, Hiddensee and Gröde.

For this, we need the driving time from every municipality to every other one, about 115 million numbers. [OSRM](https://project-osrm.org/) computes them from the roads of OpenStreetMap on our own computer, and [this script](https://github.com/RobKuebler/dashing-salesman/blob/main/.scratch/closing-the-gaps/germany.py) does the whole job. The small streets of all Germany did not fit into memory, so it uses the roads from motorways down to unclassified ones, plus all streets around ferry and car train terminals.

Then the matrix goes to `from_matrix`, and `solve` gets 60 seconds. Because of one-way streets and the like, A to B and B to A differ here, but `solve` notices that by itself. Since we gave it times, this is a *fast* tour and not a short one. The kilometres just follow from it. How close to the best it gets, and how other solvers do on the same matrix, is on [the performance page](performance.md#road-matrix-of-germany).

The map is made like the one [of Europe](europe.md#put-it-on-a-map), only that OSRM also returns the roads between the places. [The script that draws it](https://github.com/RobKuebler/dashing-salesman/blob/main/docs/figures/germany_roads.py) is in the repository.

Sources: places from the [Federal Statistical Office (Destatis)](https://www.destatis.de/DE/Themen/Laender-Regionen/Regionales/Gemeindeverzeichnis/), roads from [OpenStreetMap](https://www.openstreetmap.org/copyright) (ODbL), outlines from [Natural Earth](https://www.naturalearthdata.com/) (public domain). The street map is loaded from OpenStreetMap while you look at it.
