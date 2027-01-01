# Example: Germany by car

The [first tour of Germany](germany.md) went as the crow flies. Cars need roads. This time we drive to **every German municipality that a car can reach**, 10,743 of them, and back home: 65,299 km, or 1,300 hours behind the wheel.

```{raw} html
<iframe src="_static/germany-roads-map.html" title="The tour by car through all German municipalities on a map you can zoom into"
        style="width: 100%; height: 70vh; border: 0" loading="lazy" allowfullscreen></iframe>
```

Zoom in to follow the roads. Closer in, the municipalities appear as dots, and the pointer over one shows its name. You can also <a href="_static/germany-roads-map.html">open the map on its own</a>.

Eight places that you cannot reach by car are left out: Helgoland, Juist, Langeoog, Spiekeroog, Wangerooge, Baltrum, Hiddensee and Gröde.

## Solve it

We need the driving time from every municipality to every other one, about 115 million numbers. [OSRM](https://project-osrm.org/) computes them from the roads of OpenStreetMap on our own computer. [This script](https://github.com/RobKuebler/dashing-salesman/blob/main/.scratch/closing-the-gaps/germany.py), `germany.py`, does the whole job and writes the matrix to a file. The small streets of all Germany did not fit into memory, so it routes on the roads from motorways down to unclassified ones, plus all streets around ferry and car train terminals. Then the matrix goes to `solve` as it is. A to B and B to A differ here, because of one-way streets and the like. `solve` notices that by itself.

```python
import dashing_salesman as ds
import germany  # the script above

times = germany.load("matrix/germany.mat")[0]  # seconds, 10,743 x 10,743
trip = ds.Instance.from_matrix(times).solve(time_budget=60)
```

The tour on the map is one such run. It is the fastest tour we want, not the shortest: we gave `solve` times, and the kilometres follow from them. How close to the best it gets, and how other solvers do on the same matrix, is on [the performance page](performance.md#road-matrix-of-germany).

## Put it on a map

The map is the [same as for Europe](europe.md#put-it-on-a-map), with one difference: the line does not go straight from place to place. OSRM also returns the roads between them, and we simplify them so that the file stays small. [The script that draws it](https://github.com/RobKuebler/dashing-salesman/blob/main/docs/figures/germany_roads.py) is in the repository.

Sources: places from the [Federal Statistical Office (Destatis)](https://www.destatis.de/DE/Themen/Laender-Regionen/Regionales/Gemeindeverzeichnis/), roads from [OpenStreetMap](https://www.openstreetmap.org/copyright) (ODbL), outlines from [Natural Earth](https://www.naturalearthdata.com/) (public domain). The street map is loaded from OpenStreetMap while you look at it.
