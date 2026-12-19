lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.repository.core.data import (
    Milestone,
    PlayedRun,
    RunOutcome,
    Stretch,
)
from sm_tools.repository.core.progress import Stop, measure
from sm_tools.repository.shell.progress import (
    MOVIE_PROGRESS,
    read_admitted,
    read_progress,
)
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.repository_data import RepositoryDataError


def test_only_a_power_on_run_supplies_reach_and_stop() -> None:
    runs = FrozenList((
        PlayedRun(
            row="power-on",
            start=0,
            end=12,
            held=4,
            outcome=RunOutcome(status="unsupported", cut=5),
            seed_frame=0,
            origin="power-on",
        ),
        PlayedRun(
            row="seeded",
            start=6,
            end=11,
            held=5,
            outcome=RunOutcome(status="pass"),
            seed_frame=2,
            origin="seeded",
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

    assert progress.consecutive_frames == 4
    power_on, *_ = runs
    assert progress.selected == power_on
    assert progress.stop == Stop(
        frame=5, status="unsupported", reason=None, issue=1
    )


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
origin = "power-on"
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

    assert (progress.total, progress.consecutive_frames) == (8, 5)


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
origin = "power-on"
frames = [1, 5]
outcome = { status = "pass" }
""",
        encoding="utf-8",
    )
    with pytest.raises(RepositoryDataError, match="held"):
        _ = read_admitted(tmp_path)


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
        _ = read_admitted(tmp_path)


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
        _ = read_admitted(tmp_path)


def test_every_reviewed_masked_field_names_an_issue_or_a_tag() -> None:
    assert all(row.issues or row.tags for row in read_admitted(ROOT))


def test_progress_rejects_a_second_origin(tmp_path: Path) -> None:
    path = tmp_path / MOVIE_PROGRESS
    path.parent.mkdir(parents=True)
    _ = path.write_text(
        """movie = "any"
stretch = []
[[run]]
row = "any-power-on"
start = 0
end = 6
held = 6
seed_frame = 0
origin = "power-on"
power_on = "seeded"
frames = [1, 6]
outcome = { status = "pass" }
""",
        encoding="utf-8",
    )
    with pytest.raises(RepositoryDataError, match="power_on"):
        _ = read_admitted(tmp_path)
