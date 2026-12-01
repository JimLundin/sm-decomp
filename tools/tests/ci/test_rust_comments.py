lazy from pathlib import Path

lazy import pytest

from sm_tools.ci.shell.rust_comments import main
from sm_tools.shell.process import checked


def test_comment_exception_only_permits_an_opening_spec_marker(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.chdir(tmp_path)
    _ = checked(("git", "init", "-q"))
    source = tmp_path / "crates/clean/sample/src/lib.rs"
    source.parent.mkdir(parents=True)
    spec = tmp_path / "docs/behaviours/sample.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text("### TakeStep\n", encoding="utf-8")
    _ = (tmp_path / "exceptions.toml").write_text(
        """[[exception]]
path = "crates/clean/sample/src/lib.rs"
rule = "comment"
reason = "TakeStep mirror marker"
""",
        encoding="utf-8",
    )

    marker = "pub(crate) fn step() {\n    // Spec: TakeStep.\n}\n"
    _ = source.write_text(marker, encoding="utf-8")
    assert main() == 0
    _ = capsys.readouterr()
    _ = source.write_text(
        marker + "fn unrelated() {\n    // This is an ordinary comment.\n}\n",
        encoding="utf-8",
    )
    assert main() == 1
    output = capsys.readouterr().out
    assert "crates/clean/sample/src/lib.rs:5:" in output
