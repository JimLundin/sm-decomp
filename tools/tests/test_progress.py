lazy from pathlib import Path

from sm_tools.repository.progress import measure
from sm_tools.repository.shell.progress import read_progress
lazy from sm_tools.repository.data import PlayedRun


def test_progress_counts_overlaps_once_and_preserves_gaps() -> None:
    runs: list[PlayedRun] = [
        {
            "row": "power-on",
            "start": 0,
            "end": 12,
            "seed_frame": 0,
            "power_on": True,
            "held": 4,
            "outcome": {"status": "unsupported", "cut": 5},
        },
        {
            "row": "overlap",
            "start": 6,
            "end": 11,
            "seed_frame": 2,
            "power_on": False,
            "held": 5,
            "outcome": {"status": "pass"},
        },
        {
            "row": "later",
            "start": 1,
            "end": 6,
            "seed_frame": 8,
            "power_on": False,
            "held": 5,
            "outcome": {"status": "pass"},
        },
        {
            "row": "holds-nothing",
            "start": 3,
            "end": 5,
            "seed_frame": 7,
            "power_on": False,
            "held": 0,
            "outcome": {"status": "difference", "cut": 4},
        },
    ]
    progress = measure(
        {"name": "Example", "movie": "any", "ends": "any-example:1"},
        12,
        [
            {"name": "First", "frames": (1, 5), "issue": 1},
            {"name": "Second", "frames": (6, 12), "issue": 2},
        ],
        runs,
    )

    assert (
        progress["total"],
        progress["from_power_on"],
        progress["passing"],
    ) == (12, 4, 11)
    assert [
        (part["from_power_on"], part["passing"])
        for part in progress["stretches"]
    ] == [(4, 5), (0, 6)]
    assert [(run["frames"], run["stop_frame"]) for run in progress["runs"]] == [
        ((1, 4), 5),
        ((3, 7), 7),
        ((9, 13), 13),
        (None, 8),
    ]


def test_report_uses_the_named_end_seed(tmp_path: Path) -> None:
    documents = {
        "docs/architecture/domains.toml": """[milestone]
name = "Example"
movie = "any"
ends = "any-example:2"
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
        "scenarios/replay/stretches.toml": """movie = "any"
[[stretch]]
name = "First"
frames = [1, 8]
issue = 1
""",
        "scenarios/replay/played.toml": """movie = "any"
[[run]]
row = "any-power-on"
start = 0
end = 6
held = 5
seed_frame = 0
power_on = true
frames = [1, 5]
outcome = { status = "unsupported", cut = 6, dependency = "example" }
""",
    }
    for name, content in documents.items():
        path = tmp_path / name
        path.parent.mkdir(exist_ok=True, parents=True)
        _ = path.write_text(content, encoding="utf-8")

    progress = read_progress(tmp_path)

    assert (
        progress["total"],
        progress["from_power_on"],
        progress["passing"],
    ) == (8, 5, 5)
