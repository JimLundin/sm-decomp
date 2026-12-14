from sys import executable
lazy from pathlib import Path

from checks.runtime.process import ProcessResult, run


def check(root: Path, source: Path) -> ProcessResult:
    marker = source.relative_to(root).as_posix()
    return run(
        executable,
        "-c",
        f"""from sm_tools.ci.shell.rust_comments import main
from std.collections import FrozenOrderedSet
raise SystemExit(main(markers=FrozenOrderedSet(({marker!r},)), fixtures=()))
""",
        cwd=str(root),
    )


def initialize(root: Path) -> None:
    done = run("git", "init", "-q", cwd=str(root))
    assert done.returncode == 0, done.stderr


def test_comment_exception_only_permits_an_opening_spec_marker(
    tmp_path: Path,
) -> None:
    initialize(tmp_path)
    source = tmp_path / "crates/clean/sample/src/lib.rs"
    source.parent.mkdir(parents=True)
    spec = tmp_path / "docs/behaviours/sample.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text("### TakeStep\n", encoding="utf-8")

    marker = "pub(crate) fn step() {\n    // Spec: TakeStep.\n}\n"
    _ = source.write_text(marker, encoding="utf-8")
    assert check(tmp_path, source).returncode == 0
    _ = source.write_text(
        """pub(crate) fn step() {
    // Spec: TakeStep.
    // SAFETY: No memory is accessed.
    unsafe {}
}
""",
        encoding="utf-8",
    )
    assert check(tmp_path, source).returncode == 0

    _ = source.write_text(
        marker + "fn unrelated() {\n    // This is an ordinary comment.\n}\n",
        encoding="utf-8",
    )
    done = check(tmp_path, source)
    assert done.returncode == 1
    assert "crates/clean/sample/src/lib.rs:5:" in done.stdout

    _ = source.with_name("other.rs").write_text(marker, encoding="utf-8")
    _ = source.write_text(marker, encoding="utf-8")
    other_check = check(tmp_path, source)
    assert other_check.returncode == 1
    assert "crates/clean/sample/src/other.rs:2:" in other_check.stdout


def test_comment_exception_requires_a_matching_source_file(
    tmp_path: Path,
) -> None:
    initialize(tmp_path)
    source = tmp_path / "crates/clean/sample/src/lib.rs"
    missing = check(tmp_path, source)
    assert missing.returncode == 1
    assert "crates/clean/sample/src/lib.rs:" in missing.stdout


def test_a_marker_names_an_entry_of_any_spec_its_crate_holds(
    tmp_path: Path,
) -> None:
    initialize(tmp_path)
    source = tmp_path / "crates/clean/area/src/second.rs"
    source.parent.mkdir(parents=True)
    specs = tmp_path / "docs/behaviours"
    specs.mkdir(parents=True)
    _ = (specs / "demo-one.md").write_text("### TakeStep\n", encoding="utf-8")
    _ = (specs / "demo-two.md").write_text("### TakeTurn\n", encoding="utf-8")
    _ = source.write_text(
        "pub(crate) fn turn() {\n    // Spec: TakeTurn.\n}\n", encoding="utf-8"
    )
    unplanned = check(tmp_path, source)
    assert unplanned.returncode == 1
    assert "requires a mirror marker" in unplanned.stdout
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
    assert check(tmp_path, source).returncode == 0
