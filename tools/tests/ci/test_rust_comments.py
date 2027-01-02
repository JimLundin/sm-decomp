from pathlib import PurePosixPath
from sys import executable
lazy from pathlib import Path

from checks.base.exceptions import load
from checks.runtime.process import ProcessResult, run
from standards_rust.rules.sources import rust_source
from std.collections import FrozenList, FrozenOrderedDict
lazy from checks.base.comments import Source

from sm_tools.shell.interfaces.ci.rust_comments import (
    BOOL_FIXTURES,
    lint_count_issues,
)


def check(root: Path) -> ProcessResult:
    return run(
        executable,
        "-c",
        """from sm_tools.shell.interfaces.ci.rust_comments import main
raise SystemExit(main(fixtures=()))
""",
        cwd=str(root),
    )


def initialize(root: Path, source: Path, *, function: str, entry: str) -> None:
    done = run("git", "init", "-q", cwd=str(root))
    assert done.returncode == 0, done.stderr
    ledger = root / "tools/ledgers/mirrors.toml"
    ledger.parent.mkdir(parents=True)
    _ = ledger.write_text(
        f"""[[mirror]]
path = "{source.relative_to(root).as_posix()}"
function = "{function}"
entry = "{entry}"
""",
        encoding="utf-8",
    )


def sample(root: Path) -> Path:
    source = root / "crates/clean/sample/src/lib.rs"
    initialize(root, source, function="step", entry="TakeStep")
    source.parent.mkdir(parents=True)
    spec = root / "docs/behaviours/game/sample.md"
    spec.parent.mkdir(parents=True)
    _ = spec.write_text("### TakeStep\n", encoding="utf-8")

    return source


def test_a_mirror_requires_one_visible_function(tmp_path: Path) -> None:
    source = sample(tmp_path)
    for invalid in (
        "fn step() {}",
        "pub fn elsewhere() {}",
        "fn outer() { pub fn step() {} }",
        "#[cfg(test)] pub fn step() {}",
        "impl First { pub fn step() {} } impl Second { pub fn step() {} }",
    ):
        _ = source.write_text(invalid, encoding="utf-8")
        rejected = check(tmp_path)
        assert rejected.returncode == 1
        assert "one visible function named step" in rejected.stdout


def test_a_mirror_cannot_exempt_comments(tmp_path: Path) -> None:
    source = sample(tmp_path)
    visible = "pub(crate) fn step() {}\n"
    _ = source.write_text(visible, encoding="utf-8")
    assert check(tmp_path).returncode == 0
    _ = source.write_text(
        """pub(crate) fn step() {
    // SAFETY: No memory is accessed.
    unsafe {}
}
""",
        encoding="utf-8",
    )
    assert check(tmp_path).returncode == 0

    marker = "pub(crate) fn step() {\n    // Spec: TakeStep.\n}\n"
    for commented in (marker, visible + "// An ordinary comment.\n"):
        _ = source.write_text(commented, encoding="utf-8")
        done = check(tmp_path)
        assert done.returncode == 1
        assert "crates/clean/sample/src/lib.rs:2:" in done.stdout

    _ = source.with_name("other.rs").write_text(marker, encoding="utf-8")
    _ = source.write_text(visible, encoding="utf-8")
    other_check = check(tmp_path)
    assert other_check.returncode == 1
    assert "crates/clean/sample/src/other.rs:2:" in other_check.stdout


def test_a_mirror_requires_a_matching_source_file(tmp_path: Path) -> None:
    source = tmp_path / "crates/clean/sample/src/lib.rs"
    initialize(tmp_path, source, function="step", entry="TakeStep")
    missing = check(tmp_path)
    assert missing.returncode == 1
    assert "crates/clean/sample/src/lib.rs:" in missing.stdout


def test_a_mirror_names_an_entry_of_any_spec_its_crate_holds(
    tmp_path: Path,
) -> None:
    source = tmp_path / "crates/clean/area/src/second.rs"
    initialize(tmp_path, source, function="turn", entry="TakeTurn")
    source.parent.mkdir(parents=True)
    specs = tmp_path / "docs/behaviours/game"
    specs.mkdir(parents=True)
    _ = (specs / "demo-one.md").write_text("### TakeStep\n", encoding="utf-8")
    _ = (specs / "demo-two.md").write_text("### TakeTurn\n", encoding="utf-8")
    _ = source.write_text("pub(crate) fn turn() {}\n", encoding="utf-8")
    unplanned = check(tmp_path)
    assert unplanned.returncode == 1
    assert "TakeTurn is absent" in unplanned.stdout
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
    assert check(tmp_path).returncode == 0


def test_fixture_boolean_expectations_stay_counted() -> None:
    declaration = (
        "#[expect(clippy::struct_excessive_bools)] struct Flags { set: bool }"
    )
    expected = rust_source(declaration)
    fixtures: FrozenOrderedDict[str, Source] = FrozenOrderedDict.of_pairs(
        (file, expected) for file in BOOL_FIXTURES
    )
    exceptions = load(None)
    assert not FrozenList.of(lint_count_issues(fixtures, exceptions=exceptions))

    fixture, _ = BOOL_FIXTURES
    _, _, without_expect = declaration.partition("] ")
    missing = rust_source(without_expect)
    extra = rust_source(f"{declaration} {declaration}")
    other = PurePosixPath(fixture).with_name("other.rs").as_posix()
    source = "crates/clean/demo/src/lib.rs"
    for path, changed in (
        (fixture, missing),
        (fixture, extra),
        (other, expected),
        (source, expected),
    ):
        findings = lint_count_issues(
            fixtures | FrozenOrderedDict((path, changed)),
            exceptions=exceptions,
        )
        assert FrozenList.of(issue.location for issue in findings) == (path,)
