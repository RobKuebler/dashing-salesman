"""Writes a tour on a map to zoom into, as one HTML file. Used by the examples in the docs."""

import json
import re
from pathlib import Path

LEAFLET = "https://unpkg.com/leaflet@1.9.4/dist/leaflet"

PAGE = """<!DOCTYPE html>
<meta charset="utf-8"><title>Tour map</title>
<meta name="viewport" content="width=device-width, initial-scale=1">
<link rel="stylesheet" href="LEAFLET.css" crossorigin
    integrity="sha256-p4NxAoJBhIIN+hmNHrzRCf9tD/miZyoHS5obTRR9BMY=">
<script src="LEAFLET.js" crossorigin
    integrity="sha256-20nQCchB9co0qIjJZRGuk2/Z9VM+kNiyxNV1lvTlZBo="></script>
<style>html, body, #map { height: 100%; margin: 0 } #map { background: #cfe3f0 }</style>
<div id="map"></div>
<script>
const line = LINE;
const places = PLACES;
const map = L.map("map", {preferCanvas: true});
// The country outlines are part of this file. They show if the street map does not load.
L.geoJSON(BORDERS,
    {interactive: false, style: {color: "#999", weight: 1, fillColor: "#f5f3ee", fillOpacity: 1}}).addTo(map);
map.createPane("streets").style.zIndex = 450;
map.getPane("streets").style.pointerEvents = "none";
L.tileLayer("https://tile.openstreetmap.org/{z}/{x}/{y}.png", {
    pane: "streets", maxZoom: 19,
    attribution: '&copy; <a href="https://www.openstreetmap.org/copyright">OpenStreetMap</a> contributors'
        + " | borders: Natural Earth | " + CREDIT,
}).addTo(map);
map.createPane("tour").style.zIndex = 460;
const renderer = L.canvas({pane: "tour"});
const tour = L.polyline(line, {renderer, color: "#257de0", weight: 1.5}).addTo(map);
const dots = places.map(([latitude, longitude, name]) =>
    L.circleMarker([latitude, longitude], {renderer, color: "#191919", weight: 0, fillOpacity: 1})
        .bindTooltip(() => document.createTextNode(name)));
// Dots only close up: further out, they would cover the tour.
const layer = L.layerGroup(dots);
const show = () => {
    if (map.getZoom() < 9) return layer.remove();
    dots.forEach(dot => dot.setRadius(map.getZoom() < 10 ? 2.5 : 3.5));
    layer.addTo(map);
};
map.on("zoomend", show);
map.fitBounds(tour.getBounds());
show();
</script>
"""


def save_map(file, line, places, borders, credit):
    """`line` is a list of [latitude, longitude], `places` one of [latitude, longitude, name].
    `borders` is a GeoJSON file, `credit` names the sources of the data."""

    def script(value):  # a name must not be able to end the <script> element
        return json.dumps(value, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")

    # Fill the template in one pass over its own words, so data is never searched for them.
    values = {
        "LEAFLET": LEAFLET,
        "LINE": script(line),
        "PLACES": script(places),
        "BORDERS": Path(borders).read_text(encoding="utf-8").replace("<", "\\u003c"),
        "CREDIT": script(credit),
    }
    parts = re.split("(" + "|".join(values) + ")", PAGE)
    Path(file).write_text("".join(values.get(part, part) for part in parts), encoding="utf-8")
