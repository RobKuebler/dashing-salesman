import doctest
import re
from pathlib import Path

import dashing_salesman as ds

ROOT = Path(__file__).parent.parent


def blocks(text, language):
    return re.findall(rf"^```{language}\n(.*?)^```$", text, re.MULTILINE | re.DOTALL)


def test_readme_examples_run():
    examples = blocks((ROOT / "README.md").read_text(encoding="utf-8"), "python")
    assert examples
    # One after the other, as a reader would, so later ones can use earlier names.
    namespace = {}
    for number, example in enumerate(examples):
        exec(compile(example, f"README.md, Python example {number + 1}", "exec"), namespace)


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
