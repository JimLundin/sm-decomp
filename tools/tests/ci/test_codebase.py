lazy from pathlib import Path

from sm_tools.ci.core.codebase import FileLines, code_map, groups
from sm_tools.ci.shell.codebase import other_text

FILES = (
    FileLines("a/nested/model.rs", "Rust", 4, 2, 1, 1),
    FileLines("a/doc.md", "Markdown", 7, 6, 0, 1),
    FileLines("a&b/lib.rs", "Rust", 6, 4, 0, 2),
)


def test_language_rows_and_total_use_physical_lines() -> None:
    rows = groups(tuple((f.language, f) for f in FILES))
    assert [(row.name, row.lines) for row in rows] == [
        ("Rust", 10),
        ("Markdown", 7),
    ]
    assert sum(row.lines for row in rows) == 17


def test_map_rolls_up_descendants_and_keeps_sibling_paths_separate() -> None:
    report = code_map(FILES, "abc")
    a = report.index("<summary><code>a</code> · 11 lines · 64.7% · 2 files")
    nested = report.index(
        "<summary><code>nested</code> · 4 lines · 23.5% · 1 file"
    )
    sibling = report.index(
        "<summary><code>a&amp;b</code> · 6 lines · 35.3% · 1 file"
    )
    assert a < nested < sibling


def test_skipped_text_counts_blanks_and_binary_files_stay_out(
    tmp_path: Path,
) -> None:
    path = tmp_path / "unknown"
    _ = path.write_bytes(b"line\n \nlast")
    assert other_text(path, tmp_path) == FileLines(
        "unknown", "Other text", 3, 2, 0, 1
    )
    _ = path.write_bytes(b"data\0")
    assert other_text(path, tmp_path) is None
