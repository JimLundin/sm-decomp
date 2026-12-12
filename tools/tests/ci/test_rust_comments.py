from sys import executable
from typing import Final
lazy from pathlib import Path

from sm_tools.shell.process import Finished, checked, run

RUST_COMMENTS: Final = (
    "from sm_tools.ci.shell.rust_comments import main; raise SystemExit(main())"
)


def rust_comments(root: Path) -> Finished:
    return run((executable, "-c", RUST_COMMENTS), cwd=root)


def test_comment_exception_only_permits_an_opening_spec_marker(
    tmp_path: Path,
) -> None:
    _ = checked(("git", "init", "-q"), cwd=tmp_path)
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
    assert rust_comments(tmp_path).status == 0
    _ = source.write_text(
        marker + "fn unrelated() {\n    // This is an ordinary comment.\n}\n",
        encoding="utf-8",
    )
    done = rust_comments(tmp_path)
    assert done.status == 1
    assert "crates/clean/sample/src/lib.rs:5:" in done.stdout.decode()


def test_a_marker_names_an_entry_of_any_spec_its_crate_holds(
    tmp_path: Path,
) -> None:
    _ = checked(("git", "init", "-q"), cwd=tmp_path)
    source = tmp_path / "crates/clean/area/src/second.rs"
    source.parent.mkdir(parents=True)
    specs = tmp_path / "docs/behaviours"
    specs.mkdir(parents=True)
    _ = (specs / "demo-one.md").write_text("### TakeStep\n", encoding="utf-8")
    _ = (specs / "demo-two.md").write_text("### TakeTurn\n", encoding="utf-8")
    _ = (tmp_path / "exceptions.toml").write_text(
        """[[exception]]
path = "crates/clean/area/src/second.rs"
rule = "comment"
reason = "TakeTurn mirror marker"
""",
        encoding="utf-8",
    )
    _ = source.write_text(
        "pub(crate) fn turn() {\n    // Spec: TakeTurn.\n}\n", encoding="utf-8"
    )
    unplanned = rust_comments(tmp_path)
    assert unplanned.status == 1
    assert "requires a mirror marker" in unplanned.stdout.decode()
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
    assert rust_comments(tmp_path).status == 0
