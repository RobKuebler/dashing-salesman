"""Fails unless the release tag given as argument is the workspace version, with or without "v"."""

import sys
import tomllib

tag = sys.argv[1]
with open("Cargo.toml", "rb") as file:
    version = tomllib.load(file)["workspace"]["package"]["version"]
if tag not in (version, f"v{version}"):
    sys.exit(f"release tag {tag!r} is not the workspace version {version}")
