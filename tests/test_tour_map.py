"""The map writer of the example pages in the docs."""

import importlib.util
import json
from pathlib import Path

file = Path(__file__).parent.parent / "docs" / "data" / "tour_map.py"
spec = importlib.util.spec_from_file_location("tour_map", file)
tour_map = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tour_map)


def test_names_cannot_leave_the_data(tmp_path):
    borders = tmp_path / "borders.json"
    borders.write_text('{"type": "FeatureCollection", "features": []}', encoding="utf-8")
    name = "Évil </script><img src=x onerror=alert(1)>"
    page = tmp_path / "map.html"

    tour_map.save_map(page, [[50.0, 8.0], [51.0, 9.0]], [[50.0, 8.0, name]], borders, "places: test")

    html = page.read_text(encoding="utf-8")
    assert "<img" not in html
    data = html.split("const places = ", 1)[1].split(";\n", 1)[0]
    assert json.loads(data) == [[50.0, 8.0, name]]
    # Leaflet would read a string as HTML.
    assert "createTextNode(name)" in html
