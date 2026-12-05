from collections.abc import Mapping, Sequence

import msgspec
from ordered import FrozenList

from sm_tools.ci.core.codebase import embedded_tree
from sm_tools.repository.files import tagged
lazy from sm_tools.repository.files import Counts

type File = tuple[str, int, int, int, int]
type Directory = Mapping[str, Mapping[str, File] | File]
FIELDS = ("language", "lines", "code", "comments", "blanks")


class Report(msgspec.Struct, frozen=True, rename="camel"):
    revision: str
    file_fields: Sequence[str]
    tree: Mapping[str, Directory | File]


def decoded(encoded: str) -> Report:
    return msgspec.json.decode(encoded, type=Report)


def tree(measurements: Mapping[str, tuple[str, Counts]]) -> str:
    paths = (*measurements, "uncounted")
    return embedded_tree({
        "files": tagged(paths, measurements, (), ()),
        "revision": "abc",
        "packages": FrozenList(),
    })


def test_tree_encodes_directory_boundaries_and_file_metrics() -> None:
    measurements: dict[str, tuple[str, Counts]] = {
        "a/nested/model.rs": (
            "Rust",
            {"lines": 4, "code": 2, "comments": 1, "blanks": 1},
        ),
        "a/doc.md": (
            "Markdown",
            {"lines": 7, "code": 6, "comments": 0, "blanks": 1},
        ),
        "a&b/model.rs": (
            "Rust",
            {"lines": 6, "code": 4, "comments": 0, "blanks": 2},
        ),
    }
    encoded = tree(measurements)
    report = decoded(encoded)
    assert (report.revision, tuple(report.file_fields)) == ("abc", FIELDS)
    assert report.tree == {
        "a": {
            "nested": {"model.rs": ("Rust", 4, 2, 1, 1)},
            "doc.md": ("Markdown", 7, 6, 0, 1),
        },
        "a&b": {"model.rs": ("Rust", 6, 4, 0, 2)},
    }
    assert tree(dict(reversed(measurements.items()))) == encoded


def test_embedding_does_not_let_a_name_end_the_script_element() -> None:
    encoded = tree({
        "name<": (
            "</script>",
            {"lines": 0, "code": 0, "comments": 0, "blanks": 0},
        )
    })
    assert "<" not in encoded
    report = decoded(encoded)
    assert (report.revision, tuple(report.file_fields)) == ("abc", FIELDS)
    assert report.tree == {"name<": ("</script>", 0, 0, 0, 0)}
