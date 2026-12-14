lazy from pathlib import Path

from std.collections import FrozenOrderedSet
lazy import pytest

from sm_tools.ci.shell import rust_comments
from sm_tools.shell.git import git


def test_comment_exception_only_permits_an_opening_spec_marker(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.chdir(tmp_path)
    git(str(tmp_path), "init", "-q").check_returncode()
    source = tmp_path / "crates/clean/sample/src/lib.rs"
    source.parent.mkdir(parents=True)
    spec = tmp_path / "docs/behaviours/sample.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text("### TakeStep\n", encoding="utf-8")
    monkeypatch.setattr(
        rust_comments,
        "MARKER_FILES",
        FrozenOrderedSet((source.relative_to(tmp_path).as_posix(),)),
    )
    monkeypatch.setattr(rust_comments, "FIXTURES", ())

    marker = "pub(crate) fn step() {\n    // Spec: TakeStep.\n}\n"
    _ = source.write_text(marker, encoding="utf-8")
    assert rust_comments.main() == 0
    _ = source.write_text(
        """pub(crate) fn step() {
    // Spec: TakeStep.
    // SAFETY: No memory is accessed.
    unsafe {}
}
""",
        encoding="utf-8",
    )
    assert rust_comments.main() == 0
    _ = capsys.readouterr()
    _ = source.write_text(
        marker + "fn unrelated() {\n    // This is an ordinary comment.\n}\n",
        encoding="utf-8",
    )
    assert rust_comments.main() == 1
    output = capsys.readouterr().out
    assert "crates/clean/sample/src/lib.rs:5:" in output

    other = source.with_name("other.rs")
    _ = other.write_text(marker, encoding="utf-8")
    _ = source.write_text(marker, encoding="utf-8")
    assert rust_comments.main() == 1
    assert "crates/clean/sample/src/other.rs:2:" in capsys.readouterr().out

    other.unlink()
    source.unlink()
    assert rust_comments.main() == 1
    assert "crates/clean/sample/src/lib.rs:" in capsys.readouterr().out


def test_a_marker_names_an_entry_of_any_spec_its_crate_holds(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    monkeypatch.chdir(tmp_path)
    git(str(tmp_path), "init", "-q").check_returncode()
    source = tmp_path / "crates/clean/area/src/second.rs"
    source.parent.mkdir(parents=True)
    specs = tmp_path / "docs/behaviours"
    specs.mkdir(parents=True)
    _ = (specs / "demo-one.md").write_text("### TakeStep\n", encoding="utf-8")
    _ = (specs / "demo-two.md").write_text("### TakeTurn\n", encoding="utf-8")
    monkeypatch.setattr(
        rust_comments,
        "MARKER_FILES",
        FrozenOrderedSet((source.relative_to(tmp_path).as_posix(),)),
    )
    monkeypatch.setattr(rust_comments, "FIXTURES", ())
    _ = source.write_text(
        "pub(crate) fn turn() {\n    // Spec: TakeTurn.\n}\n", encoding="utf-8"
    )
    assert rust_comments.main() == 1
    _ = capsys.readouterr()
    plan = tmp_path / "docs/architecture/domains.toml"
    plan.parent.mkdir(parents=True)
    _ = plan.write_text(
        """[[model]]
name = "demo-one"
crate = "area"

[[model]]
name = "demo-two"
crate = "area"
""",
        encoding="utf-8",
    )
    assert rust_comments.main() == 0
