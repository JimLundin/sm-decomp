from collections.abc import Mapping, Sequence

import msgspec
from std.collections import FrozenList
from std.result import Ok

from sm_tools.ci.core.codebase import admitted_markdown, embedded_tree
from sm_tools.repository.core.data import Admitted
from sm_tools.repository.core.files import tagged
from sm_tools.repository.core.progress import by_tag, owned
lazy from sm_tools.repository.core.files import Counts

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
    match embedded_tree({
        "files": tagged(
            paths, measurements=measurements, packages=(), test_targets=()
        ),
        "revision": "abc",
        "packages": FrozenList(),
    }):
        case Ok(encoded):
            return encoded
        case failed:
            raise AssertionError(failed.error)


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


def test_admitted_items_render_under_their_linked_issue() -> None:
    markdown = admitted_markdown(
        owned([
            Admitted(kind="borrowed", item="lag", issues=[1049]),
            Admitted(kind="seed-held", item="the language", issues=[1153]),
        ])
    )

    assert (
        "#### [#1049](https://github.com/JimLundin/sm-decomp/issues/1049)\n\n- Borrowed:\n  - lag\n"
        in markdown
    )
    assert "- Held by the seed:\n  - the language\n" in markdown
    assert "Held by the seed:\n  - lag" not in markdown


def test_masked_fields_render_under_their_issue_or_domain_tag() -> None:
    admitted = [
        Admitted(kind="masked", item="OAM: the caret", tags=["E1"]),
        Admitted(
            kind="masked", item="the random draw during lag", issues=[1049]
        ),
    ]

    markdown = admitted_markdown(owned(admitted), tags=by_tag(admitted))

    assert "- Masked:\n  - the random draw during lag\n" in markdown
    assert "#### Domain E1\n\n- Masked:\n  - OAM: the caret\n" in markdown
