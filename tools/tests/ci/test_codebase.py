import json
from typing import cast
lazy from pathlib import Path

from sm_tools.ci.core.codebase import FileLines, embedded_tree
from sm_tools.ci.shell.codebase import other_text


def test_tree_encodes_directory_boundaries_and_file_metrics() -> None:
    files = (
        FileLines("a/nested/model.rs", "Rust", 4, 2, 1, 1),
        FileLines("a/doc.md", "Markdown", 7, 6, 0, 1),
        FileLines("a&b/model.rs", "Rust", 6, 4, 0, 2),
    )
    encoded = embedded_tree(files, "abc")
    assert cast("object", json.loads(encoded)) == {
        "revision": "abc",
        "fileFields": ["language", "lines", "code", "comments", "blanks"],
        "tree": {
            "a": {
                "nested": {"model.rs": ["Rust", 4, 2, 1, 1]},
                "doc.md": ["Markdown", 7, 6, 0, 1],
            },
            "a&b": {"model.rs": ["Rust", 6, 4, 0, 2]},
        },
    }
    assert embedded_tree(tuple(reversed(files)), "abc") == encoded


def test_embedding_does_not_let_a_name_end_the_script_element() -> None:
    encoded = embedded_tree(
        (FileLines("name<", "</script>", 0, 0, 0, 0),), "abc"
    )
    assert "<" not in encoded
    assert cast("object", json.loads(encoded)) == {
        "revision": "abc",
        "fileFields": ["language", "lines", "code", "comments", "blanks"],
        "tree": {"name<": ["</script>", 0, 0, 0, 0]},
    }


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
