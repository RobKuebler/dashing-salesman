"""The check that stops a GitHub release from publishing under the wrong version."""

import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).parent.parent


def check(tag, tmp_path):
    (tmp_path / "Cargo.toml").write_text('[workspace.package]\nversion = "1.2.3"\n', encoding="utf-8")
    script = ROOT / ".github/check_release_tag.py"
    return subprocess.run([sys.executable, script, tag], cwd=tmp_path, capture_output=True, text=True)


@pytest.mark.parametrize("tag", ["1.2.3", "v1.2.3"])
def test_tag_of_the_workspace_version_passes(tag, tmp_path):
    assert check(tag, tmp_path).returncode == 0


@pytest.mark.parametrize("tag", ["1.2.4", "v1.2", "1.2.3-rc1", "vv1.2.3", ""])
def test_any_other_tag_fails_and_names_both(tag, tmp_path):
    result = check(tag, tmp_path)
    assert result.returncode != 0
    assert repr(tag) in result.stderr and "1.2.3" in result.stderr
