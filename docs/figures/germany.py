"""Runs the Python examples of germany.md, which prints their output and draws the map."""

import os
import re
from pathlib import Path

import matplotlib

matplotlib.use("Agg")
docs = Path(__file__).parent.parent
page = (docs / "germany.md").read_text(encoding="utf-8")
os.chdir(docs / "data")
namespace = {}
for example in re.findall(r"^```python\n(.*?)^```$", page, re.MULTILINE | re.DOTALL):
    exec(example, namespace)
Path("germany.png").replace(docs / "_static" / "germany.png")
