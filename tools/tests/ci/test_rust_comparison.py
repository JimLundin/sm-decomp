from pathlib import PurePosixPath
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.rust_comparison import (
    Finding,
    compare_findings,
    render_comparison,
    render_summary,
)
lazy from sm_tools.core.ci.rust_comparison import Findings, Sources

FILE: Final = PurePosixPath("crates/game/src/player.rs")
RENAMED: Final = PurePosixPath("crates/game/src/actor.rs")
RULE: Final = "rust:one"
CRATE: Final = "game"
MESSAGE: Final = "report this"


def _finding(
    line: int,
    *,
    path: PurePosixPath = FILE,
    message: str = MESSAGE,
) -> Finding:
    return Finding(
        path=path, line=line, message=message, rule=RULE, crate=CRATE
    )


def _findings(*lines: int, path: PurePosixPath = FILE) -> Findings:
    return FrozenList(_finding(line, path=path) for line in lines)


def _source(*lines: str, path: PurePosixPath = FILE) -> Sources:
    return FrozenOrderedDict(((path, FrozenList(lines)),))


def test_unchanged_tree_preserves_distinct_and_duplicate_occurrences() -> None:
    source = _source("repeated", "repeated")
    findings = _findings(1, 1, 2)
    result = compare_findings(
        findings,
        findings,
        base_sources=source,
        head_sources=source,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.ambiguities
    assert FrozenList(pair.base for pair in result.remaining) == findings
    assert FrozenList(pair.head for pair in result.remaining) == findings


def test_diff_shifts_lines_in_an_edited_renamed_file() -> None:
    before = _source("starter", "reported", "tail")
    after = _source("// intro", "starter", "reported", "tail", path=RENAMED)
    result = compare_findings(
        _findings(2),
        _findings(3, path=RENAMED),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(((FILE, RENAMED),)),
    )

    assert not result.additions
    assert not result.removals
    assert not result.ambiguities
    (pair,) = result.remaining
    assert pair.base == _finding(2)
    assert pair.head == _finding(3, path=RENAMED)


def test_fewer_duplicate_reports_removes_one_occurrence() -> None:
    source = _source("reported")
    result = compare_findings(
        _findings(1, 1),
        _findings(1),
        base_sources=source,
        head_sources=source,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert result.removals == _findings(1)
    assert not result.ambiguities
    assert len(result.remaining) == 1


def test_copied_code_with_distinct_context_reports_the_copy_as_added() -> None:
    before = _source("original", "reported", "end", "separator")
    after = _source(
        "original",
        "reported",
        "end",
        "separator",
        "copy",
        "reported",
        "end",
    )
    result = compare_findings(
        _findings(2),
        _findings(2, 6),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert result.additions == _findings(6)
    assert not result.removals
    assert not result.ambiguities
    assert len(result.remaining) == 1


def test_copy_to_an_unrelated_file_is_added() -> None:
    before = _source("reported")
    after = FrozenOrderedDict((
        *before.items(),
        *_source("reported", path=RENAMED).items(),
    ))
    result = compare_findings(
        _findings(1),
        FrozenList((_finding(1), _finding(1, path=RENAMED))),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert result.additions == _findings(1, path=RENAMED)
    assert not result.removals
    assert not result.ambiguities
    assert len(result.remaining) == 1


def test_fix_and_regression_are_visible_at_equal_totals() -> None:
    before = _source("first_problem", "clean")
    after = _source("cleaned", "second_problem")
    result = compare_findings(
        _findings(1),
        _findings(2),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert result.additions == _findings(2)
    assert result.removals == _findings(1)
    assert not result.remaining
    assert not result.ambiguities
    assert "| rust&#58;one | game | 1 | 1 | 0 | 0 | 0 | 0 |" in render_summary(
        result
    )


def test_move_with_unique_context_is_matched() -> None:
    block = ("fn report() {", "    prepare", "    bad", "    finish", "}")
    barrier = FrozenList(f"safe_{line}" for line in range(12))
    before = _source(*block, *barrier)
    after = _source(*barrier, *block)
    result = compare_findings(
        _findings(3),
        _findings(15),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.ambiguities
    (pair,) = result.remaining
    assert pair.head == _finding(15)


def test_identical_context_at_competing_locations_is_ambiguous() -> None:
    block = ("fn report() {", "    prepare", "    bad", "    finish", "}")
    before = _source(*block)
    after = _source(*block, *block)
    result = compare_findings(
        _findings(3),
        _findings(3, 8),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.remaining
    (ambiguity,) = result.ambiguities
    assert ambiguity.base == _findings(3)
    assert ambiguity.head == _findings(3, 8)
    assert "| rust&#58;one | game | 0 | 0 | 0 | 0 | 1 | 2 |" in render_summary(
        result
    )
    detailed = render_comparison(result)
    assert "actor.rs" not in detailed
    assert "player.rs:3" in detailed
    assert "player.rs:8" in detailed


def test_report_escapes_untrusted_fields() -> None:
    path = PurePosixPath("crates/game/src/[a|b].rs")
    source = _source("reported", path=path)
    tag = chr(60) + "script" + chr(62)
    finding = _finding(
        1, path=path, message=f"{tag} & [x](https://evil.test)\n# header"
    )
    result = compare_findings(
        FrozenList(),
        FrozenList((finding,)),
        base_sources=FrozenOrderedDict(),
        head_sources=source,
        renames=FrozenOrderedDict(),
    )
    detailed = render_comparison(result)

    assert tag not in detailed
    assert "[x](" not in detailed
    assert "\n# header" not in detailed
    assert "&#91;a&#124;b&#93;.rs:1" in detailed
    assert "&#60;script&#62;" in detailed


def test_shift_preserves_repeated_lines_in_a_long_file() -> None:
    repeated = ("poll",) * 400
    before = _source(*repeated)
    after = _source("// inserted header", *repeated)
    result = compare_findings(
        _findings(200),
        _findings(201),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.ambiguities
    (pair,) = result.remaining
    assert pair.head == _finding(201)


def test_same_unique_line_without_preserved_context_needs_review() -> None:
    before = _source("alpha", "reported", "beta")
    after = _source("gamma", "delta", "reported", "epsilon")
    result = compare_findings(
        _findings(2),
        _findings(3),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.remaining
    (ambiguity,) = result.ambiguities
    assert ambiguity.base == _findings(2)
    assert ambiguity.head == _findings(3)


def test_internal_insertion_preserves_repeated_lines_when_order_is_unique() -> (
    None
):
    repeated = ("poll",) * 200
    before = _source(*repeated, *repeated)
    after = _source(*repeated, "// inserted marker", *repeated)
    result = compare_findings(
        _findings(150, 250),
        _findings(150, 251),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.additions
    assert not result.removals
    assert not result.ambiguities
    assert FrozenList(pair.head for pair in result.remaining) == _findings(
        150, 251
    )


def test_a_shared_closing_brace_cannot_hide_a_regression_in_another_function() -> (
    None
):
    problem = "    risky().unwrap_or_default();"
    clean = "    safe();"
    before = _source("fn first() {", problem, "}", "fn last() {", clean, "}")
    after = _source("fn first() {", clean, "}", "fn last() {", problem, "}")
    result = compare_findings(
        _findings(2),
        _findings(5),
        base_sources=before,
        head_sources=after,
        renames=FrozenOrderedDict(),
    )

    assert not result.remaining
    (ambiguity,) = result.ambiguities
    assert ambiguity.base == _findings(2)
    assert ambiguity.head == _findings(5)
