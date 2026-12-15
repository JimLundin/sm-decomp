lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.repository.core.data import (
    Admitted,
    Milestone,
    PlayedRun,
    RunDetails,
    RunOutcome,
    Stretch,
)
from sm_tools.repository.core.progress import by_tag, measure, owned
from sm_tools.repository.shell.progress import (
    MOVIE_PROGRESS,
    read_by_tag,
    read_owned,
    read_progress,
)
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import RepositoryDataError


def test_progress_counts_overlaps_once_and_preserves_gaps() -> None:
    runs = FrozenList((
        PlayedRun(
            row="power-on",
            start=0,
            end=12,
            held=4,
            outcome=RunOutcome(status="unsupported", details=RunDetails(cut=5)),
            seed_frame=0,
            power_on=True,
        ),
        PlayedRun(
            row="overlap",
            start=6,
            end=11,
            held=5,
            outcome=RunOutcome(status="pass"),
            seed_frame=2,
            power_on=False,
        ),
        PlayedRun(
            row="later",
            start=1,
            end=6,
            held=5,
            outcome=RunOutcome(status="pass"),
            seed_frame=8,
            power_on=False,
        ),
        PlayedRun(
            row="holds-nothing",
            start=3,
            end=5,
            held=0,
            outcome=RunOutcome(status="difference", details=RunDetails(cut=4)),
            seed_frame=7,
            power_on=False,
        ),
    ))
    progress = measure(
        Milestone(name="Example", movie="any", ends="any-example:1"),
        total=12,
        stretches=FrozenList((
            Stretch(name="First", frames=(1, 5), issue=1),
            Stretch(name="Second", frames=(6, 12), issue=2),
        )),
        runs=runs,
    )

    assert (progress.total, progress.from_power_on, progress.passing) == (
        12,
        4,
        11,
    )
    assert [
        (part.from_power_on, part.passing) for part in progress.stretches
    ] == [(4, 5), (0, 6)]
    assert [(run.frames, run.stop_frame) for run in progress.runs] == [
        ((1, 4), 5),
        ((3, 7), 7),
        ((9, 13), 13),
        (None, 8),
    ]


def test_report_uses_the_named_end_seed(tmp_path: Path) -> None:
    documents = FrozenOrderedDict.of({
        "docs/architecture/domains.toml": """[milestone]
name = "Example"
movie = "any"
ends = "any-example:2"
needs = ["doors"]
""",
        "movies/room-seeds-any.toml": """[[seed]]
room = "0000"
movie_frame = 4
capture.any-example = { room_index = 1 }

[[seed]]
room = "0000"
movie_frame = 8
capture.any-example = { room_index = 2 }
""",
        "scenarios/replay/movie-progress.toml": """movie = "any"
[[run]]
row = "any-power-on"
start = 0
end = 6
held = 5
seed_frame = 0
power_on = true
frames = [1, 5]
outcome = { status = "unsupported", cut = 6, dependency = "example" }

[[stretch]]
name = "First"
frames = [1, 8]
issue = 1
""",
    })
    for name, content in documents.items():
        path = tmp_path / name
        path.parent.mkdir(exist_ok=True, parents=True)
        _ = path.write_text(content, encoding="utf-8")

    progress = read_progress(tmp_path)

    assert (progress.total, progress.from_power_on, progress.passing) == (
        8,
        5,
        5,
    )


def test_progress_requires_the_held_cut(tmp_path: Path) -> None:
    path = tmp_path / "scenarios/replay/movie-progress.toml"
    path.parent.mkdir(parents=True)
    _ = path.write_text(
        """movie = "any"
stretch = []
[[run]]
row = "any-power-on"
start = 0
end = 6
seed_frame = 0
power_on = true
frames = [1, 5]
outcome = { status = "pass" }
""",
        encoding="utf-8",
    )
    with pytest.raises(RepositoryDataError, match="held"):
        _ = read_owned(tmp_path)


def test_admitted_items_are_listed_under_each_owning_issue() -> None:
    owners = owned(
        FrozenList((
            Admitted(kind="borrowed", item="lag", issues=FrozenList((1049,))),
            Admitted(
                kind="borrowed",
                item="lag and audio",
                issues=FrozenList((1049, 1050)),
            ),
            Admitted(
                kind="seed-held",
                item="the language",
                issues=FrozenList((1153,)),
            ),
        ))
    )

    assert [
        (owner.issue, FrozenList(owner.borrowed), FrozenList(owner.seed_held))
        for owner in owners
    ] == [
        (1049, ("lag", "lag and audio"), ()),
        (1050, ("lag and audio",), ()),
        (1153, (), ("the language",)),
    ]


def test_an_admitted_item_must_name_an_issue(tmp_path: Path) -> None:
    path = tmp_path / MOVIE_PROGRESS
    path.parent.mkdir(parents=True)
    _ = path.write_text(
        """movie = "any"
run = []
stretch = []

[[admitted]]
kind = "borrowed"
item = "lag"
issues = []
""",
        encoding="utf-8",
    )

    with pytest.raises(RepositoryDataError, match="issues"):
        _ = read_owned(tmp_path)


def test_every_reviewed_admitted_item_names_an_issue() -> None:
    owners = read_owned(ROOT)

    assert owners
    assert all(owner.borrowed or owner.seed_held for owner in owners)


def test_a_masked_item_is_listed_under_its_issues_and_its_tags() -> None:
    admitted = FrozenList((
        Admitted(
            kind="masked", item="OAM: the caret", tags=FrozenList(("E1",))
        ),
        Admitted(
            kind="masked",
            item="partial writes during lag",
            issues=FrozenList((1049,)),
            tags=FrozenList(("E2",)),
        ),
    ))

    assert [
        (owner.issue, FrozenList(owner.masked)) for owner in owned(admitted)
    ] == [(1049, ("partial writes during lag",))]
    assert [
        (group.tag, FrozenList(group.masked)) for group in by_tag(admitted)
    ] == [("E1", ("OAM: the caret",)), ("E2", ("partial writes during lag",))]


@pytest.mark.parametrize(
    ("entry", "why"),
    FrozenList((
        ('kind = "masked"\nitem = "OAM"\n', "no issues and no domain tag"),
        (
            'kind = "borrowed"\nitem = "lag"\nissues = [1049]\ntags = ["T1"]\n',
            "only a masked item",
        ),
    )),
)
def test_an_admitted_item_needs_its_kind_of_owner(
    tmp_path: Path, entry: str, why: str
) -> None:
    path = tmp_path / MOVIE_PROGRESS
    path.parent.mkdir(parents=True)
    _ = path.write_text(
        f'movie = "any"\nrun = []\nstretch = []\n\n[[admitted]]\n{entry}',
        encoding="utf-8",
    )

    with pytest.raises(RepositoryDataError, match=why):
        _ = read_owned(tmp_path)


def test_every_reviewed_masked_field_names_an_issue_or_a_tag() -> None:
    assert read_by_tag(ROOT)
