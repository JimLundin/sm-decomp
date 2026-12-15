from typing import Annotated, Final, NamedTuple, final

from pydantic import Field
from std.collections import FrozenList, FrozenOrderedDict
from std.decode import decoded_json
from std.result import Ok
lazy from std.collections import ReadableMapping

from sm_tools.ci.core.codebase import admitted_markdown, embedded_tree
from sm_tools.repository.core.data import Admitted
from sm_tools.repository.core.files import (
    Counts,
    GitRevision,
    Repository,
    tagged,
)
from sm_tools.repository.core.progress import by_tag, owned
from sm_tools.shell import decoding


@final
class File(NamedTuple):
    language: str
    lines: int
    code: int
    comments: int
    blanks: int


type Directory = FrozenOrderedDict[str, FrozenOrderedDict[str, File] | File]
FIELDS: Final = FrozenList(("language", "lines", "code", "comments", "blanks"))


@final
class Report(NamedTuple):
    revision: str
    file_fields: Annotated[FrozenList[str], Field(alias="fileFields")]
    tree: FrozenOrderedDict[str, Directory | File]


def decoded(encoded: str) -> Report:
    return decoding.decoded(decoded_json(encoded, Report), "report")


def tree(measurements: ReadableMapping[str, tuple[str, Counts]]) -> str:
    paths = (*measurements, "uncounted")
    built = embedded_tree(
        Repository(
            files=FrozenOrderedDict(
                tagged(
                    paths,
                    measurements=measurements,
                    packages=(),
                    test_targets=(),
                )
            ),
            revision=GitRevision("abc"),
            packages=FrozenList(),
        )
    )
    assert isinstance(built, Ok), built
    return built.value


def test_tree_encodes_directory_boundaries_and_file_metrics() -> None:
    measurements = FrozenOrderedDict.of({
        "a/nested/model.rs": (
            "Rust",
            Counts(lines=4, code=2, comments=1, blanks=1),
        ),
        "a/doc.md": ("Markdown", Counts(lines=7, code=6, comments=0, blanks=1)),
        "a&b/model.rs": ("Rust", Counts(lines=6, code=4, comments=0, blanks=2)),
    })
    encoded = tree(measurements)
    report = decoded(encoded)
    assert (report.revision, FrozenList(report.file_fields)) == (
        "abc",
        FIELDS,
    )
    assert report.tree == FrozenOrderedDict.of({
        "a": FrozenOrderedDict.of({
            "nested": FrozenOrderedDict.of({"model.rs": ("Rust", 4, 2, 1, 1)}),
            "doc.md": ("Markdown", 7, 6, 0, 1),
        }),
        "a&b": FrozenOrderedDict.of({"model.rs": ("Rust", 6, 4, 0, 2)}),
    })
    assert tree(FrozenOrderedDict(reversed(measurements.items()))) == encoded


def test_embedding_does_not_let_a_name_end_the_script_element() -> None:
    encoded = tree(
        FrozenOrderedDict.of({
            "name<": (
                "</script>",
                Counts(lines=0, code=0, comments=0, blanks=0),
            )
        })
    )
    assert "<" not in encoded
    report = decoded(encoded)
    assert (report.revision, FrozenList(report.file_fields)) == (
        "abc",
        FIELDS,
    )
    assert report.tree == FrozenOrderedDict.of({
        "name<": ("</script>", 0, 0, 0, 0)
    })


def test_admitted_items_render_under_their_linked_issue() -> None:
    markdown = admitted_markdown(
        owned(
            FrozenList((
                Admitted(
                    kind="borrowed", item="lag", issues=FrozenList((1049,))
                ),
                Admitted(
                    kind="seed-held",
                    item="the language",
                    issues=FrozenList((1153,)),
                ),
            ))
        )
    )

    assert (
        "#### [#1049](https://github.com/JimLundin/sm-decomp/issues/1049)\n\n- Borrowed:\n  - lag\n"
        in markdown
    )
    assert "- Held by the seed:\n  - the language\n" in markdown
    assert "Held by the seed:\n  - lag" not in markdown


def test_masked_fields_render_under_their_issue_or_domain_tag() -> None:
    admitted = FrozenList((
        Admitted(
            kind="masked", item="OAM: the caret", tags=FrozenList(("E1",))
        ),
        Admitted(
            kind="masked",
            item="the random draw during lag",
            issues=FrozenList((1049,)),
        ),
    ))

    markdown = admitted_markdown(owned(admitted), tags=by_tag(admitted))

    assert "- Masked:\n  - the random draw during lag\n" in markdown
    assert "#### Domain E1\n\n- Masked:\n  - OAM: the caret\n" in markdown
