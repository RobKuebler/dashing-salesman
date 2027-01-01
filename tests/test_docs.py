import doctest
import re
import shutil
from pathlib import Path

import dashing_salesman as ds
import pytest

ROOT = Path(__file__).parent.parent


def blocks(text, language):
    return re.findall(rf"^```{language}\n(.*?)^```$", text, re.MULTILINE | re.DOTALL)


@pytest.mark.parametrize(
    "pages",
    [["README.md"], ["docs/index.md", "docs/guide.md"], ["docs/germany.md"], ["docs/europe.md"], ["docs/solve/lower-bound.md"]],
)
def test_page_examples_run(pages, tmp_path, monkeypatch):
    # The examples of Germany and Europe read files and draw maps.
    for name in ("germany.csv", "europe.csv", "borders.json", "tour_map.py"):
        shutil.copy(ROOT / "docs/data" / name, tmp_path)
    monkeypatch.syspath_prepend(str(tmp_path))
    monkeypatch.chdir(tmp_path)
    monkeypatch.setenv("MPLBACKEND", "agg")
    # One after the other, as a reader would, so later ones can use earlier names.
    namespace = {}
    for page in pages:
        examples = blocks((ROOT / page).read_text(encoding="utf-8"), "python")
        assert examples
        for number, example in enumerate(examples):
            exec(compile(example, f"{page}, Python example {number + 1}", "exec"), namespace)


def test_readme_rust_example_is_the_crate_example():
    # `cargo test --doc` runs the crate example, so the README must show the same code.
    lib = (ROOT / "dashing-salesman/src/lib.rs").read_text(encoding="utf-8")
    lines = re.findall(r"^//! ?(.*)$", lib, re.MULTILINE)
    (crate,) = blocks("\n".join(lines) + "\n", "")
    crate = "".join(line for line in crate.splitlines(True) if not line.startswith("# "))
    readme = (ROOT / "README.md").read_text(encoding="utf-8")
    assert blocks(readme, "rust") == [crate]


def test_docstring_examples_run():
    classes = [value for name, value in vars(ds).items() if isinstance(value, type) and not name.startswith("_")]
    documented = [ds, *classes]
    documented += [member for owner in classes for name, member in vars(owner).items() if not name.startswith("_")]
    parser = doctest.DocTestParser()
    runner = doctest.DocTestRunner()
    for item in documented:
        text = getattr(item, "__doc__", None) or ""
        runner.run(parser.get_doctest(text, {"Instance": ds.Instance}, repr(item), None, 0))
    assert runner.tries > 0 and runner.failures == 0
