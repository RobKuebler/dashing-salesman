from importlib.metadata import version as installed_version

project = "Dashing Salesman"
release = installed_version("dashing-salesman")
version = release

extensions = ["sphinx.ext.autodoc", "myst_parser"]
# Notes for coding agents, not part of the site.
exclude_patterns = ["_build", "agents", "adr"]
# Lets links point at headings.
myst_heading_anchors = 3
myst_enable_extensions = ["colon_fence"]

html_theme = "furo"
html_static_path = ["_static"]
html_css_files = ["docs.css"]
html_logo = "_static/logo.png"
html_favicon = "_static/favicon.png"
html_show_copyright = False
html_title = f"Dashing Salesman {release}"
