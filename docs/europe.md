# Example: a tour of Europe

Germany is [done](germany.md), so let us think bigger: **every place in Europe with at least 10,000 inhabitants**, from Portugal to the Urals. That makes 10,030 stops. Iceland, Cyprus and Turkey are left out, and some places are districts of larger cities. As before, we travel as the crow flies, even across the sea.

Here is one tour that `solve` found in 30 seconds: 165,587 km, at most 0.92% longer than the shortest one, measured on a flat map.

```{raw} html
<iframe src="_static/europe-map.html" title="The tour through Europe on a map you can zoom into"
        style="width: 100%; height: 70vh; border: 0" loading="lazy" allowfullscreen></iframe>
```

Zoom in until the places appear as dots, and move the pointer over one to see its name. You can also <a href="_static/europe-map.html">open the map on its own</a>.

You need three files: the places, {download}`europe.csv <data/europe.csv>`, the country outlines, {download}`borders.json <data/borders.json>`, and {download}`tour_map.py <data/tour_map.py>`, which writes the map. The places come from [GeoNames](https://www.geonames.org/) ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)), the outlines from [Natural Earth](https://www.naturalearthdata.com/) (public domain). The street map is loaded from [OpenStreetMap](https://www.openstreetmap.org/copyright) while you look at it.

## Solve it

We flatten the earth with the Lambert projection from [the Germany example](germany.md#flatten-the-earth), with two parallels that suit Europe. Then `solve` gets 30 seconds.

```python
import csv

import numpy as np
import dashing_salesman as ds

with open("europe.csv", encoding="utf-8") as file:
    places = list(csv.DictReader(file))
latitude = np.radians([float(place["latitude"]) for place in places])
longitude = np.radians([float(place["longitude"]) for place in places])

EARTH = 6371  # radius in km


def lambert(latitude, longitude):
    south, north = np.radians([35, 65])
    stretch = lambda angle: np.tan(np.pi / 4 + angle / 2)
    cone = np.log(np.cos(south) / np.cos(north)) / np.log(stretch(north) / stretch(south))
    radius = EARTH * np.cos(south) * (stretch(south) / stretch(latitude)) ** cone / cone
    angle = cone * (longitude - np.radians(15))
    return np.column_stack([radius * np.sin(angle), -radius * np.cos(angle)])


instance = ds.Instance.from_coordinates(lambert(latitude, longitude))  # km
trip = instance.solve(time_budget=30)
bound = instance.lower_bound()
print(f"{len(places)} places, {trip.cost:.0f} km")
print(f"at most {100 * (trip.cost / bound - 1):.2f}% above the shortest tour")
```

One run printed this. Yours can differ a little, because the search depends on the clock:

```text
10030 places, 165587 km
at most 0.92% above the shortest tour
```

The kilometres are those of the flat map. Europe is large, so the projection stretches and shrinks distances by a few percent, more than within one country. If that matters to you, pass [distances on the sphere](germany.md#bring-your-own-distances) as a matrix.

## Put it on a map

The map is one HTML file. The tour is the list of places in the order of the trip, closed by returning to the first one:

```python
from tour_map import save_map

points = [[float(p["latitude"]), float(p["longitude"]), p["name"]] for p in (places[city] for city in trip.order)]
line = [point[:2] for point in points + points[:1]]
save_map("europe-map.html", line, points, "borders.json", "places: GeoNames, CC BY 4.0")
```

The map needs a connection for the street map and for [Leaflet](https://leafletjs.com/), which draws it. Open it through a web server, for example `python -m http.server`: OpenStreetMap does not serve its map to a page opened straight from a file.
