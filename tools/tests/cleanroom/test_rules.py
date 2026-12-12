import shutil
from pathlib import Path
lazy from collections.abc import Sequence

import pytest
from std.result import Err

from sm_tools.cleanroom.core import rules
from sm_tools.cleanroom.core.layering import module_of
from sm_tools.cleanroom.core.source_rules import zero_or_one
from sm_tools.cleanroom.core.tokens import literal_path
from sm_tools.cleanroom.shell import rules as shell
from sm_tools.cleanroom.shell.cleanroom import run
from sm_tools.repository.core.rust import Kind, typed_tokens

REPO = Path(__file__).resolve().parent.parent.parent.parent
FIXTURES = REPO / "tools/cleanroom/rule_fixtures"
PACKAGE = '[package]\nname = "demo"\nedition.workspace = true\n\n'
LINTS = "[lints]\nworkspace = true\n\n"
MIN_FIXTURES = 70


def tags(root: Path, policy: rules.Policy | None = None) -> list[str]:
    found = shell.check(root, policy or shell.load_policy(REPO))
    return [finding.text() for finding in found]


def refused(found: Sequence[str], tag: str) -> bool:
    return any(f": {tag}: " in finding for finding in found)


def test_the_clean_fixture_passes() -> None:
    assert tags(FIXTURES / "clean") == []


def test_every_other_fixture_is_refused_by_its_tag() -> None:
    fixtures = [
        path for path in sorted(FIXTURES.iterdir()) if "__" in path.name
    ]
    unrefused = [
        path.name for path in fixtures if not refused(tags(path), tag_of(path))
    ]
    assert len(fixtures) > MIN_FIXTURES
    assert unrefused == []


def tag_of(fixture: Path) -> str:
    tag, _, _ = fixture.name.partition("__")
    return tag


@pytest.fixture
def demo(tmp_path: Path) -> Path:
    root = tmp_path / "root"
    _ = shutil.copytree(FIXTURES / "clean", root)
    return root


def workspace(root: Path, deps: str) -> None:
    _ = (root / "Cargo.toml").write_text(
        f'[workspace.package]\nedition = "2024"\n\n[workspace.dependencies]\n{deps}\n',
        encoding="utf-8",
    )


def member(root: Path, section: str, deps: str) -> None:
    _ = (root / "crates/clean/demo/Cargo.toml").write_text(
        f"{PACKAGE}{LINTS}[{section}]\n{deps}\n", encoding="utf-8"
    )


def pinned(name: str) -> str:
    text = (REPO / "Cargo.toml").read_text(encoding="utf-8")
    return next(
        line for line in text.splitlines() if line.startswith(f"{name} = ")
    )


def test_an_inherited_dependency_takes_the_workspace_version_and_features(
    demo: Path,
) -> None:
    workspace(demo, pinned("serde"))
    member(
        demo,
        "dependencies",
        'serde = { workspace = true, features = ["derive"] }',
    )
    assert tags(demo) == []
    workspace(demo, 'serde = "=0.0.1"')
    assert refused(tags(demo), "dep-registry")
    _, _, version = pinned("serde").partition("= ")
    workspace(demo, f"serde = {{ version = {version}, features = ['rc'] }}")
    assert refused(tags(demo), "dep-registry")
    workspace(demo, pinned("serde"))
    member(
        demo, "dependencies", 'serde = { workspace = true, features = ["rc"] }'
    )
    assert refused(tags(demo), "dep-registry")
    member(demo, "dependencies", "toml.workspace = true")
    workspace(demo, pinned("toml"))
    assert refused(tags(demo), "dep-registry")
    workspace(demo, 'toml = { version = "=1", registry = "other" }')
    assert refused(tags(demo), "dep-git")


def test_allowed_deps_refuse_short_rows_and_unpinned_crates(
    tmp_path: Path,
) -> None:
    workspace(tmp_path, 'loose = "1"')
    found = shell.workspace(tmp_path / "Cargo.toml")
    short = "loose normal # no features"
    assert rules.policy(found, "loose normal -\n", {}) == Err(
        rules.Unpinned("loose")
    )
    assert rules.policy(found, f"# note\n\n{short}\n", {}) == Err(
        rules.NotThreeColumns(short)
    )


def test_an_unreadable_manifest_fails_the_command(demo: Path) -> None:
    workspace(demo, "toml = {")
    with pytest.raises(shell.UnreadableError):
        _ = tags(demo)


def test_zero_and_one_in_every_spelling() -> None:
    small = ["0", "1", "0x0", "0b1", "1u8", "0_u16", "1.0", "0.0f32", "00"]
    large = ["2", "15_i16", "0x7FFF", "0b10", "0.5", "1e5", "10"]
    assert [text for text in small if not zero_or_one(text)] == []
    assert [text for text in large if zero_or_one(text)] == []


def test_a_file_is_its_module() -> None:
    paths = ["lib.rs", "a/mod.rs", "a/b.rs", "library.rs", "domain.rs"]
    assert [module_of(path) for path in paths] == [
        "crate",
        "crate::a",
        "crate::a::b",
        "crate::library",
        "crate::domain",
    ]


def kinds(src: str) -> list[tuple[Kind, str]]:
    return [(token.kind, token.text) for token in typed_tokens(src)]


def test_comments_strings_and_chars_hide_their_contents() -> None:
    src = "fn a() { /* b */ let s = (\"e // f\", 'g', '\\n', r#\"h\"#); } // i\nfn j() {}"
    words = [text for kind, text in kinds(src) if kind == Kind.WORD]
    assert words == ["fn", "a", "let", "s", "fn", "j"]


def test_numbers_fields_and_operators_split_as_rust_does() -> None:
    assert kinds("fn f() { t.2; 1.5e-3; 0..=15; x >>= 2; std::$m; }")[5:] == [
        (Kind.WORD, "t"),
        (Kind.PUNCT, "."),
        (Kind.FIELD, "2"),
        (Kind.PUNCT, ";"),
        (Kind.NUM, "1.5e-3"),
        (Kind.PUNCT, ";"),
        (Kind.NUM, "0"),
        (Kind.PUNCT, "..="),
        (Kind.NUM, "15"),
        (Kind.PUNCT, ";"),
        (Kind.WORD, "x"),
        (Kind.PUNCT, ">>="),
        (Kind.NUM, "2"),
        (Kind.PUNCT, ";"),
        (Kind.WORD, "std"),
        (Kind.PUNCT, "::"),
        (Kind.PUNCT, "$"),
        (Kind.WORD, "m"),
        (Kind.PUNCT, ";"),
        (Kind.CLOSE, "}"),
    ]


def test_lifetimes_are_not_chars_and_lines_count() -> None:
    tokens = typed_tokens("fn f<'a>() -> char {\n'b' }")
    assert any(t.kind == Kind.LIFE and t.text == "'a" for t in tokens)
    assert any(t.kind == Kind.LIT and t.line == 2 for t in tokens)


def test_a_literal_path_is_a_plain_or_raw_string() -> None:
    tokens = typed_tokens(
        'const A: [&str; 4] = ["a/b.toml", r#"c.md"#, "q\\"", b"x"];'
    )
    literals = [token for token in tokens if token.kind == Kind.LIT]
    assert [literal_path(token) for token in literals] == [
        "a/b.toml",
        "c.md",
        None,
        None,
    ]


def test_a_crate_reads_the_spec_and_vectors_of_each_domain_it_holds(
    demo: Path,
) -> None:
    tests = demo / "crates/clean/demo/tests"
    spec = (tests / "spec.rs").read_text(encoding="utf-8")
    _ = (tests / "other_spec.rs").write_text(
        spec.replace("demo", "other"), encoding="utf-8"
    )
    policy = shell.load_policy(REPO)
    found = tags(demo, policy)
    assert refused(found, "include-path")
    assert refused(found, "vector-read")
    both = rules.Policy(
        policy.denied, policy.approved, {"demo": "demo", "other": "demo"}
    )
    assert tags(demo, both) == []
    other = rules.Policy(policy.denied, policy.approved, {"other": "demo"})
    assert refused(tags(demo, other), "vector-read")


def test_the_command_reports_and_fails_on_findings(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.chdir(REPO)
    clean, failed_clean = run(["check", str(FIXTURES / "clean")])
    found, failed = run(["check", str(FIXTURES / "lints-key__missing")])
    assert (clean, failed_clean) == ("rules: 0 findings\n", False)
    assert failed
    lints_key = "lints-key: no `[lints] workspace = true`"
    assert found == (
        f"crates/clean/demo/Cargo.toml: {lints_key}\nrules: 1 findings\n"
    )
