from pathlib import Path
from shutil import copytree
from sys import executable
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence

from sm_tools.core.cleanroom.layering import module_of
from sm_tools.core.cleanroom.rules import Policy
from sm_tools.core.cleanroom.source_rules import zero_or_one
from sm_tools.core.cleanroom.tokens import literal_path
from sm_tools.core.repository.rust import Kind, Token, typed_tokens
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.cleanroom.rules import (
    UnreadableError,
    check,
    load_policy,
)
from sm_tools.shell.application.process import output

FIXTURES: Final = ROOT / "tools/tests/data/cleanroom/rule_fixtures"
PACKAGE: Final = '[package]\nname = "demo"\nedition.workspace = true\n\n'
LINTS: Final = "[lints]\nworkspace = true\n\n"
MIN_FIXTURES: Final = 70
CLEANROOM: Final = "from sm_tools.shell.interfaces.cleanroom.cleanroom.cli import main; raise SystemExit(main())"


def tags(root: Path, policy: Policy | None = None) -> OrderedSequence[str]:
    found = check(root, policy or load_policy(ROOT))
    return FrozenList.of(finding.text() for finding in found)


def refused(found: OrderedSequence[str], tag: str) -> bool:
    return any(f": {tag}: " in finding for finding in found)


def materialized(source: Path, destination: Path) -> Path:
    root = copytree(source, destination)
    for template in root.rglob("*.rs.in"):
        _ = template.rename(template.with_suffix(""))
    return root


def test_the_clean_fixture_passes(demo: Path) -> None:
    assert not tags(demo)


def test_every_other_fixture_is_refused_by_its_tag(tmp_path: Path) -> None:
    suite = materialized(FIXTURES, tmp_path / "fixtures")
    other = suite / "include-path__other-spec"
    spec = other / "docs/behaviours/game/other.md"
    spec.parent.mkdir(parents=True, exist_ok=True)
    _ = spec.write_text("# Other\n", encoding="utf-8")
    fixtures = FrozenList.of(
        path for path in sorted(suite.iterdir()) if "__" in path.name
    )
    unrefused = FrozenList.of(
        path.name for path in fixtures if not refused(tags(path), tag_of(path))
    )
    assert len(fixtures) > MIN_FIXTURES
    assert not unrefused


def tag_of(fixture: Path) -> str:
    tag, _, _ = fixture.name.partition("__")
    return tag


@pytest.fixture
def demo(tmp_path: Path) -> Path:
    root = materialized(FIXTURES / "clean", tmp_path / "root")
    spec = root / "docs/behaviours/game/demo.md"
    spec.parent.mkdir(parents=True, exist_ok=True)
    _ = spec.write_text(
        "### Walk\n- checked: original only\n", encoding="utf-8"
    )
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
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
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
    assert not tags(demo)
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


def test_an_unreadable_manifest_fails_the_command(demo: Path) -> None:
    workspace(demo, "toml = {")
    with pytest.raises(UnreadableError):
        _ = tags(demo)


def test_a_bad_unused_workspace_dependency_is_rejected(demo: Path) -> None:
    workspace(demo, "unused = { version = 1 }")
    with pytest.raises(UnreadableError) as error:
        _ = tags(demo)
    refusal = str(error.value)
    assert str(demo / "Cargo.toml") in refusal


def test_zero_and_one_in_every_spelling() -> None:
    small = FrozenList(
        "0",
        "1",
        "0x0",
        "0b1",
        "1u8",
        "0_u16",
        "1.0",
        "0.0f32",
        "00",
    )
    large = FrozenList("2", "15_i16", "0x7FFF", "0b10", "0.5", "1e5", "10")
    assert not FrozenList.of(text for text in small if not zero_or_one(text))
    assert not FrozenList.of(text for text in large if zero_or_one(text))


def test_a_file_is_its_module() -> None:
    paths = FrozenList(
        "lib.rs",
        "a/mod.rs",
        "a/b.rs",
        "library.rs",
        "domain.rs",
    )
    assert FrozenList.of(module_of(path) for path in paths) == (
        "crate",
        "crate::a",
        "crate::a::b",
        "crate::library",
        "crate::domain",
    )


def kinds(src: str) -> OrderedSequence[tuple[Kind, str]]:
    return FrozenList.of(
        (token.kind, token.text) for token in typed_tokens(src)
    )


def is_literal(token: Token) -> bool:
    match token:
        case Token(kind=Kind.LIT):
            return True
        case _:
            return False


def test_comments_strings_and_chars_hide_their_contents() -> None:
    src = "fn a() { /* b */ let s = (\"e // f\", 'g', '\\n', r#\"h\"#); } // i\nfn j() {}"
    words = FrozenList.of(
        text for kind, text in kinds(src) if kind == Kind.WORD
    )
    assert words == ("fn", "a", "let", "s", "fn", "j")


def test_numbers_fields_and_operators_split_as_rust_does() -> None:
    assert kinds("fn f() { t.2; 1.5e-3; 0..=15; x >>= 2; std::$m; }")[5:] == (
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
    )


def test_lifetimes_are_not_chars_and_lines_count() -> None:
    tokens = typed_tokens("fn f<'a>() -> char {\n'b' }")
    assert Token(kind=Kind.LIFE, text="'a", line=1) in tokens
    assert Token(kind=Kind.LIT, text="'b'", line=2) in tokens


def test_a_literal_path_is_a_plain_or_raw_string() -> None:
    tokens = typed_tokens(
        'const A: [&str; 4] = ["a/b.toml", r#"c.md"#, "q\\"", b"x"];'
    )
    literals = FrozenList.of(token for token in tokens if is_literal(token))
    assert FrozenList.of(literal_path(token) for token in literals) == (
        "a/b.toml",
        "c.md",
        None,
        None,
    )


@pytest.mark.parametrize(
    "page_name",
    FrozenList(
        "research/demo.md",
        "research/game/demo.decode.md",
        "game/demo.gaps.md",
    ),
)
def test_research_cannot_stand_in_for_a_spec(
    demo: Path,
    page_name: str,
) -> None:
    notes = demo / "docs/behaviours" / page_name
    notes.parent.mkdir(parents=True, exist_ok=True)
    _ = notes.write_text("# Notes\n", encoding="utf-8")
    test = demo / "crates/clean/demo/tests/spec.rs"
    spec = test.read_text(encoding="utf-8")
    _ = test.write_text(
        spec.replace("game/demo.md", page_name), encoding="utf-8"
    )
    assert refused(tags(demo), "include-path")


def test_a_crate_reads_the_spec_and_vectors_of_each_domain_it_holds(
    demo: Path,
) -> None:
    tests = demo / "crates/clean/demo/tests"
    spec = (tests / "spec.rs").read_text(encoding="utf-8")
    _ = (tests / "other_spec.rs").write_text(
        spec.replace("demo", "other"), encoding="utf-8"
    )
    policy = load_policy(ROOT)
    found = tags(demo, policy)
    assert refused(found, "include-path")
    assert refused(found, "vector-read")
    both = Policy(
        denied=policy.denied,
        approved=policy.approved,
        model_crates=FrozenOrderedDict.of({"demo": "demo", "other": "demo"}),
    )
    assert not tags(demo, both)
    other = Policy(
        denied=policy.denied,
        approved=policy.approved,
        model_crates=FrozenOrderedDict.of({"other": "demo"}),
    )
    assert refused(tags(demo, other), "vector-read")


@pytest.mark.parametrize(
    "loader", FrozenList("read", "companion", "load", "load_vectors")
)
def test_vector_helpers_keep_domain_checks_on_nested_reads(
    demo: Path,
    loader: str,
) -> None:
    target = demo / "crates/clean/demo/tests/vectors.rs"

    def reads(argument: str) -> OrderedSequence[str]:
        call = f"vector_file::{loader}({argument})"
        _ = target.write_text(
            f"fn check() {{ vector_file::check_cases({call}); }}",
            encoding="utf-8",
        )
        return tags(demo)

    assert not reads('"demo"')
    for argument in ('"another"', '"../demo"', "domain"):
        assert refused(reads(argument), "vector-read")


@pytest.mark.parametrize(
    "name", FrozenList("EmptyTable", "NonEmpty", "Indexed")
)
def test_vector_types_still_require_the_owned_file(
    demo: Path,
    name: str,
) -> None:
    target = demo / "crates/clean/demo/tests/vectors.rs"
    parameter = "" if name == "EmptyTable" else "<u8>"
    types = f"use vector_file::{name}; struct Cases(vector_file::{name}{parameter});"
    _ = target.write_text(types, encoding="utf-8")
    assert not tags(demo)
    _ = target.write_text(
        types + 'fn check() { vector_file::read("other"); }', encoding="utf-8"
    )
    assert refused(tags(demo), "vector-read")


def test_even_shared_constant_conversions_cannot_suppress_cast_checks(
    demo: Path,
) -> None:
    target = demo / "crates/clean/demo/src/lib.rs"
    helper = "pub const fn index(x: u8) -> usize { x as usize }"
    attr = '#[expect(clippy::as_conversions, reason = "constant widening")]'
    _ = target.write_text(helper, encoding="utf-8")
    assert not tags(demo)
    for other in (
        attr + helper,
        attr + helper.removeprefix("pub "),
        attr + helper.replace("const ", ""),
        attr.replace("expect", "allow") + helper,
        attr.replace("as_conversions", "unwrap_used") + helper,
    ):
        _ = target.write_text(other, encoding="utf-8")
        assert refused(tags(demo), "lint-attr")


def test_a_vector_helper_cannot_disguise_a_reader_alias(demo: Path) -> None:
    target = demo / "crates/clean/demo/tests/vectors.rs"
    for statement in (
        "use vector_file::load as check_cases;",
        "use vector_file::load_vectors;",
        "vector_file::check_cases_extra();",
    ):
        _ = target.write_text(statement, encoding="utf-8")
        assert refused(tags(demo), "vector-read")


def cleanroom(*args: str) -> tuple[str, bool]:
    ran = output(executable, "-c", CLEANROOM, *args, cwd=ROOT)
    return ran.stdout.decode(), bool(ran.returncode)


def test_the_command_reports_and_fails_on_findings(demo: Path) -> None:
    clean, failed_clean = cleanroom("check", str(demo))
    missing = materialized(
        FIXTURES / "lints-key__missing", demo.parent / "missing"
    )
    found, failed = cleanroom("check", str(missing))
    assert (clean, failed_clean) == ("rules: 0 findings\n", False)
    assert failed
    lints_key = "lints-key: no `[lints] workspace = true`"
    assert found == (
        f"crates/clean/demo/Cargo.toml: {lints_key}\nrules: 1 findings\n"
    )
