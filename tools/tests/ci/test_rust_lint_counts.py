from typing import Final

from checks.base.exceptions import Exceptions, load
from checks.runtime.schemas import decode_exceptions
from standards_rust.rules.sources import rust_source
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from checks.base.comments import Source

from sm_tools.shell.interfaces.ci.rust_comments import (
    BOOL_FIXTURES,
    EXCESSIVE_BOOLS,
    lint_count_issues,
)

FILE: Final = "crates/clean/area/src/lib.rs"
EXTRA_FILE: Final = "crates/clean/area/src/extra.rs"
EXPECT: Final = f'#[expect({EXCESSIVE_BOOLS}, reason = "independent fields")]\nstruct Flags;\n'


def exceptions(path_text: str, *, count: int = 1) -> Exceptions:
    return load(
        decode_exceptions(
            f"""[[exception]]
path = "{path_text}"
rule = "{EXCESSIVE_BOOLS}"
count = {count}
reason = "the attributes cover independent flags"
"""
        )
    )


def test_counts_standalone_and_grouped_rust_attributes() -> None:
    grouped = """
#[expect(unused, clippy /* path comment */ :: struct_excessive_bools, reason = "flags, not modes")]
struct Other;
"""
    sources = FrozenOrderedDict[str, Source]((
        FILE,
        rust_source(EXPECT + grouped),
    ))
    expected = exceptions(FILE, count=2)
    assert not FrozenList.of(lint_count_issues(sources, exceptions=expected))
    single = exceptions(FILE)
    assert FrozenList.of(lint_count_issues(sources, exceptions=single))


def test_reports_stale_counts_and_uncovered_files() -> None:
    fewer = FrozenOrderedDict[str, Source]((FILE, rust_source(EXPECT)))
    declared = exceptions(FILE, count=2)
    assert FrozenList.of(lint_count_issues(fewer, exceptions=declared))
    moved = FrozenOrderedDict[str, Source]((EXTRA_FILE, rust_source(EXPECT)))
    assert FrozenOrderedSet.of(
        issue.location
        for issue in lint_count_issues(moved, exceptions=exceptions(FILE))
    ) == FrozenOrderedSet(
        EXTRA_FILE,
        f"exceptions.toml ({FILE}, {EXCESSIVE_BOOLS})",
    )


def test_moving_a_fixture_expectation_reports_both_paths() -> None:
    first, second = BOOL_FIXTURES
    moved_to = first.replace("/clean/", "/moved/", 1)
    moved = FrozenOrderedDict[str, Source](
        (first, rust_source(EXPECT)),
        (moved_to, rust_source(EXPECT)),
    )
    findings = lint_count_issues(moved, exceptions=load(None))
    assert FrozenOrderedSet.of(
        issue.location for issue in findings
    ) == FrozenOrderedSet(
        second,
        moved_to,
    )


def test_conditional_lint_declaration_cannot_use_a_direct_count() -> None:
    conditional = f'#[cfg_attr(test, expect({EXCESSIVE_BOOLS}, reason = "flags"))]\nstruct Flags;\n'
    sources = FrozenOrderedDict[str, Source]((
        FILE,
        rust_source(EXPECT + conditional),
    ))
    assert FrozenList.of(
        issue.location
        for issue in lint_count_issues(sources, exceptions=exceptions(FILE))
    ) == FrozenList(f"{FILE}:3")
