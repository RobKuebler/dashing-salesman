"""Runs the Python examples of a page with a map, which prints their output and writes the map.

uv run --group docs python docs/figures/maps.py europe
"""

import os
import re
import sys
from pathlib import Path

docs = Path(__file__).parent.parent
name = sys.argv[1]
page = (docs / f"{name}.md").read_text(encoding="utf-8")
os.chdir(docs / "data")
sys.path.insert(0, str(docs / "data"))  # for tour_map
namespace = {}
for example in re.findall(r"^```python\n(.*?)^```$", page, re.MULTILINE | re.DOTALL):
    exec(example, namespace)
Path(f"{name}-map.html").replace(docs / "_static" / f"{name}-map.html")
