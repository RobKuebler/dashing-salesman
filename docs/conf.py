from importlib.metadata import version as installed_version

project = "Dashing Salesman"
release = installed_version("dashing-salesman")
version = release

extensions = ["sphinx.ext.autodoc", "myst_parser"]
# Notes for coding agents, not part of the site.
exclude_patterns = ["_build", "agents", "adr"]
# Lets links point at headings.
myst_heading_anchors = 3

html_theme = "furo"
html_title = f"Dashing Salesman {release}"
