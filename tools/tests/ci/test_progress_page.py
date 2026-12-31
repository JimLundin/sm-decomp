from hashlib import sha256
from typing import Final, TypedDict, Unpack
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.codec import Json, JsonValue
from std.collections import FrozenList, FrozenOrderedDict
from std.result import Ok
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.codebase import percent
from sm_tools.core.ci.replay_data import LOCK, PINS
from sm_tools.core.engine_runner import Receipt, Result
from sm_tools.core.repository.data import Stretch
from sm_tools.core.repository.progress import stretch_gap
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.repository.progress import (
    MOVIE_PROGRESS,
    read_admitted,
    read_movie,
    read_progress,
)
from sm_tools.shell.interfaces.ci.codebase import WINDOW, project, snapshot
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.run_context import source_identity


@pytest.mark.parametrize(
    ("frames", "total", "shown"),
    FrozenList((
        (607, 15_196, "3.9%"),
        (5_252, 15_196, "34.5%"),
        (0, 15_196, "0.0%"),
        (15_196, 15_196, "100.0%"),
        (15_195, 15_196, "99.9%"),
        (1, 15_196, "0.1%"),
        (0, 0, "0.0%"),
    )),
)
def test_percentages_round_down_to_a_tenth(
    frames: int,
    total: int,
    shown: str,
) -> None:
    assert percent(frames, total=total) == shown


def three() -> FrozenList[Stretch]:
    return FrozenList((
        Stretch(name="Boot", frames=(1, 100), issue=1),
        Stretch(name="Title", frames=(101, 300), issue=2),
        Stretch(name="Ceres", frames=(301, 400), issue=3),
    ))


@pytest.mark.parametrize(
    ("stretches", "total", "why"),
    FrozenList((
        (three(), 401, "end at frame 400, not the milestone's 401"),
        (three()[1:], 400, "Title has frames 101 to 300, not from 1"),
        (FrozenList((*three()[:1], *three()[2:])), 400, "not from 101"),
        (
            FrozenList((Stretch(name="Back", frames=(1, 0), issue=1),)),
            0,
            "Back has frames 1 to 0",
        ),
    )),
)
def test_the_stretches_cover_the_milestone_back_to_back(
    stretches: OrderedSequence[Stretch],
    total: int,
    why: str,
) -> None:
    assert why in (stretch_gap(stretches, total=total) or "")


class Measurement(TypedDict, extra_items=JsonValue):
    movieFrames: int
    milestoneFrames: int
    reach: int | None
    alone: int | None
    borrowed: FrozenList[Borrowed] | None
    masked: FrozenList[str] | None


class Borrowed(TypedDict, closed=True):
    item: str
    issues: FrozenList[int]


def measurement(root: Path, receipt: Path) -> Measurement:
    data = Json(Measurement).parse(snapshot(root, receipt=receipt))
    assert isinstance(data, Ok)
    return data.value


def test_every_reviewed_masked_field_names_an_issue_or_a_tag() -> None:
    assert all(row.issues or row.tags for row in read_admitted(ROOT))


def test_snapshot_measures_reviewed_frames_without_claiming_credit(
    tmp_path: Path,
) -> None:
    measured = read_progress(ROOT)
    movie = read_movie(ROOT, measured.movie)
    data = measurement(ROOT, tmp_path / "missing.toml")
    assert data.get("movieFrames") == movie.get("frames")
    assert data.get("milestoneFrames") == measured.total
    assert data.get("reach") == measured.consecutive_frames
    assert (
        data.get("alone") is data.get("borrowed") is data.get("masked") is None
    )


RUN: Final = """row = "trial-power"
start = 0
end = 5
"""
REACH: Final = 5
MILESTONE: Final = 4
POWER_ON: Final = (
    """movie = "trial"
[[run]]
"""
    + RUN
    + """held = 5
seed_frame = 0
origin = "power-on"
outcome = { status = "pass" }

[[stretch]]
name = "First"
frames = [1, 4]
issue = 1
"""
)
POWER_LOAN: Final = """
[[admitted]]
kind = "borrowed"
item = "wait"
issues = [10]
"""
SEEDED_LOAN: Final = """
[[admitted]]
kind = "borrowed"
item = "reply"
issues = [20]
"""
POWER_LOCK: Final = """format = 2
[[row]]
id = "trial-power"
start = "power-on"
"""
OBSERVED: Final = (
    """[[run]]
"""
    + RUN
    + """reviewed_held = 5
observed_held = 5
reviewed_outcome = { status = "pass" }
observed_outcome = { status = "pass" }
seed_held = []
unowned = []
borrowed = ["wait"]
masked = []
verdict = "held"
"""
)
DETAIL: Final = (
    "format = 1\n"
    + OBSERVED
    + OBSERVED.replace('row = "trial-power"', 'row = "seeded"').replace(
        'borrowed = ["wait"]', 'borrowed = ["reply"]'
    )
)


def git_ok(root: Path, *args: str) -> None:
    git(str(root), *args).check_returncode()


@pytest.fixture
def checkout(tmp_path: Path) -> Path:
    root = tmp_path / "checkout"
    files = FrozenOrderedDict.of({
        "docs/architecture/domains.toml": """[milestone]
name = "Trial"
movie = "trial"
ends = "trial:1"
""",
        "movies/manifest.toml": '[[movies]]\nid = "trial"\nframes = 9\n',
        "movies/room-seeds-trial.toml": """[[seed]]
room = "0000"
movie_frame = 4
capture.trial = { room_index = 1 }
""",
        MOVIE_PROGRESS: POWER_ON + SEEDED_LOAN + POWER_LOAN,
        LOCK: POWER_LOCK,
    })
    for name, contents in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(contents, encoding="utf-8")
    git_ok(root, "init", "-q")
    git_ok(root, "add", ".")
    git_ok(
        root,
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        "Setup",
        "--no-gpg-sign",
    )
    return root


class ReceiptOptions(TypedDict, total=False, closed=True):
    movie: str
    revision: str
    job: str
    digest: str


def write_receipt(
    path: Path,
    root: Path,
    detail: str,
    **options: Unpack[ReceiptOptions],
) -> None:
    source = source_identity(root)
    assert source is not None
    digest = sha256(detail.encode()).hexdigest()
    details = path.with_name(f"{path.name}.details")
    details.mkdir(exist_ok=True)
    _ = (details / f"{digest}.toml").write_text(detail, encoding="utf-8")
    receipt = Receipt(
        revision=options.get("revision", source.revision),
        selection="played",
        inputs=FrozenOrderedDict.of({
            "mode": "reviewed",
            "movie": options.get("movie", "trial"),
            "tree": source.tree,
            "rom_sha256": PINS.rom,
            "asset_sha256": PINS.asset,
        }),
        builds=FrozenList((Result(name="build", outcome="passed"),)),
        jobs=FrozenList((
            Result(
                name=options.get("job", "reviewed"),
                outcome="passed",
                receipts=FrozenList((options.get("digest", digest),)),
            ),
        )),
    )
    _ = path.write_text(receipt.toml(), encoding="utf-8")


def test_selected_power_on_run_supplies_credit_and_owner(
    checkout: Path,
    tmp_path: Path,
) -> None:
    receipt = tmp_path / "played.toml"
    write_receipt(receipt, checkout, DETAIL)
    data = measurement(checkout, receipt)
    assert data.get("reach") == REACH
    assert data.get("alone") == 0
    assert data.get("borrowed") == FrozenList((
        FrozenOrderedDict.of({"item": "wait", "issues": FrozenList((10,))}),
    ))
    assert data.get("masked") == FrozenList()
    _ = (checkout / MOVIE_PROGRESS).write_text(
        POWER_ON + POWER_LOAN + SEEDED_LOAN, encoding="utf-8"
    )
    git_ok(checkout, "add", MOVIE_PROGRESS)
    write_receipt(receipt, checkout, DETAIL)
    assert measurement(checkout, receipt) == data
    write_receipt(
        receipt,
        checkout,
        DETAIL.replace('borrowed = ["wait"]', "borrowed = []"),
    )
    independent = measurement(checkout, receipt)
    assert independent.get("alone") == MILESTONE
    assert independent.get("borrowed") == FrozenList()


def test_power_on_disclosures_preserve_the_report_order_and_shared_owners(
    checkout: Path,
    tmp_path: Path,
) -> None:
    path = checkout / MOVIE_PROGRESS
    _ = path.write_text(
        POWER_ON
        + SEEDED_LOAN
        + POWER_LOAN
        + """
[[admitted]]
kind = "borrowed"
item = "upload"
issues = [10, 20]

[[admitted]]
kind = "masked"
item = "interrupted picture"
tags = ["E4"]
""",
        encoding="utf-8",
    )
    git_ok(checkout, "add", MOVIE_PROGRESS)
    receipt = tmp_path / "played.toml"
    detail = DETAIL.replace('["wait"]', '["upload", "wait"]').replace(
        "masked = []", 'masked = ["interrupted picture"]', 1
    )
    write_receipt(receipt, checkout, detail)
    data = measurement(checkout, receipt)
    assert data.get("masked") == FrozenList(("interrupted picture",))
    assert data.get("borrowed") == FrozenList((
        FrozenOrderedDict.of({
            "item": "upload",
            "issues": FrozenList((10, 20)),
        }),
        FrozenOrderedDict.of({"item": "wait", "issues": FrozenList((10,))}),
    ))


def test_staged_receipts_bind_the_tree_and_reject_further_edits(
    checkout: Path,
    tmp_path: Path,
) -> None:
    progress = checkout / MOVIE_PROGRESS
    first = tmp_path / "first.toml"
    second = tmp_path / "second.toml"
    _ = progress.write_text(
        POWER_ON + POWER_LOAN + SEEDED_LOAN, encoding="utf-8"
    )
    git_ok(checkout, "add", MOVIE_PROGRESS)
    write_receipt(first, checkout, DETAIL)
    _ = progress.write_text(
        POWER_ON + SEEDED_LOAN + POWER_LOAN + "\n# Second tree\n",
        encoding="utf-8",
    )
    git_ok(checkout, "add", MOVIE_PROGRESS)
    write_receipt(
        second, checkout, DETAIL.replace('borrowed = ["wait"]', "borrowed = []")
    )
    assert measurement(checkout, second).get("alone") == MILESTONE
    assert measurement(checkout, first).get("alone") is None
    _ = progress.write_text(
        POWER_ON + POWER_LOAN + SEEDED_LOAN, encoding="utf-8"
    )
    assert measurement(checkout, second).get("alone") is None
    git_ok(checkout, "add", MOVIE_PROGRESS)
    assert measurement(checkout, second).get("alone") is None
    assert measurement(checkout, first).get("alone") == 0
    _ = (checkout / "untracked").write_text("new", encoding="utf-8")
    assert measurement(checkout, first).get("alone") is None


@pytest.mark.parametrize(
    "flag", FrozenList(("--assume-unchanged", "--skip-worktree"))
)
def test_staged_receipts_reject_paths_hidden_from_status(
    checkout: Path,
    tmp_path: Path,
    flag: str,
) -> None:
    progress = checkout / MOVIE_PROGRESS
    staged = POWER_ON + POWER_LOAN + SEEDED_LOAN
    _ = progress.write_text(staged, encoding="utf-8")
    git_ok(checkout, "add", MOVIE_PROGRESS)
    receipt = tmp_path / "played.toml"
    write_receipt(receipt, checkout, DETAIL)
    assert measurement(checkout, receipt).get("alone") == 0

    before = git(str(checkout), "status", "--porcelain=v1").stdout
    git_ok(checkout, "update-index", flag, MOVIE_PROGRESS)
    _ = progress.write_text(staged + "\n# Hidden edit\n", encoding="utf-8")
    assert git(str(checkout), "status", "--porcelain=v1").stdout == before
    assert measurement(checkout, receipt).get("alone") is None


@pytest.mark.parametrize(
    ("before", "after"),
    FrozenList((
        ('row = "trial-power"', 'row = "other"'),
        ("start = 0", "start = 1"),
        ("end = 5", "end = 6"),
        ("reviewed_held = 5", "reviewed_held = 4"),
        ("observed_held = 5", "observed_held = 4"),
        (
            'reviewed_outcome = { status = "pass" }',
            'reviewed_outcome = { status = "unsupported" }',
        ),
        (
            'observed_outcome = { status = "pass" }',
            'observed_outcome = { status = "unsupported" }',
        ),
        ('verdict = "held"', 'verdict = "deviated"'),
        ("seed_held = []", 'seed_held = ["seed"]'),
        ("unowned = []", 'unowned = ["unexpected"]'),
        ('borrowed = ["wait"]', ""),
        ('borrowed = ["wait"]', 'borrowed = ["unknown"]'),
        ("masked = []", ""),
        ("masked = []", 'masked = ["wait"]'),
        (OBSERVED, OBSERVED + OBSERVED),
    )),
)
def test_mismatched_reviewed_run_gives_unknown(
    checkout: Path,
    tmp_path: Path,
    before: str,
    after: str,
) -> None:
    path = tmp_path / "played.toml"
    write_receipt(path, checkout, DETAIL.replace(before, after, 1))
    data = measurement(checkout, path)
    assert data.get("reach") == REACH
    assert (
        data.get("alone") is data.get("borrowed") is data.get("masked") is None
    )


def test_missing_or_mismatched_job_evidence_gives_unknown(
    checkout: Path,
    tmp_path: Path,
) -> None:
    path = tmp_path / "played.toml"
    for options in FrozenList[ReceiptOptions]((
        ReceiptOptions(movie="other"),
        ReceiptOptions(revision="previous"),
        ReceiptOptions(job="diagnostic"),
        ReceiptOptions(digest="0" * 64),
    )):
        write_receipt(path, checkout, DETAIL, **options)
        assert measurement(checkout, path).get("alone") is None
    write_receipt(path, checkout, DETAIL)
    digest = sha256(DETAIL.encode()).hexdigest()
    detail = tmp_path / "played.toml.details" / f"{digest}.toml"
    _ = detail.write_text(
        DETAIL.replace('borrowed = ["wait"]', "borrowed = []"), encoding="utf-8"
    )
    assert measurement(checkout, path).get("alone") is None


@pytest.mark.parametrize(
    "content", FrozenList((b"\xff", b"passed = true\n[inputs]\n"))
)
def test_an_invalid_receipt_does_not_supply_credit(
    checkout: Path,
    tmp_path: Path,
    content: bytes,
) -> None:
    path = tmp_path / "played.toml"
    _ = path.write_bytes(content)
    data = measurement(checkout, path)
    assert data.get("reach") == REACH
    assert (
        data.get("alone") is data.get("borrowed") is data.get("masked") is None
    )


def test_a_receipt_directory_does_not_supply_credit(
    checkout: Path,
    tmp_path: Path,
) -> None:
    path = tmp_path / "played.toml"
    path.mkdir()
    data = measurement(checkout, path)
    assert data.get("reach") == REACH
    assert (
        data.get("alone") is data.get("borrowed") is data.get("masked") is None
    )


@pytest.mark.parametrize("name", FrozenList((LOCK, MOVIE_PROGRESS)))
def test_credit_requires_indexed_proof_inputs(
    checkout: Path,
    tmp_path: Path,
    name: str,
) -> None:
    _ = (checkout / ".git/info/exclude").write_text(
        f"/{name}\n", encoding="utf-8"
    )
    git_ok(checkout, "rm", "--cached", "--", name)
    receipt = tmp_path / "played.toml"
    write_receipt(receipt, checkout, DETAIL)
    data = measurement(checkout, receipt)
    assert data.get("reach") == REACH
    assert (
        data.get("alone") is data.get("borrowed") is data.get("masked") is None
    )


@pytest.mark.parametrize(
    ("before", "after"),
    FrozenList((
        ('"power-on"', '"trial:1"'),
        ('id = "trial-power"', 'id = "trial-missing"'),
    )),
)
def test_credit_requires_the_real_power_on_lock_row(
    checkout: Path,
    tmp_path: Path,
    before: str,
    after: str,
) -> None:
    _ = (checkout / LOCK).write_text(
        POWER_LOCK.replace(before, after), encoding="utf-8"
    )
    git_ok(checkout, "add", LOCK)
    path = tmp_path / "played.toml"
    write_receipt(path, checkout, DETAIL)
    assert measurement(checkout, path).get("alone") is None


@pytest.mark.parametrize(
    ("before", "after"),
    FrozenList((
        ("trial-power", "other-power"),
        ("start = 0", "start = 1"),
        ("seed_frame = 0", "seed_frame = 1"),
    )),
)
def test_credit_requires_a_run_from_its_movies_power_on(
    checkout: Path,
    tmp_path: Path,
    before: str,
    after: str,
) -> None:
    declarations = POWER_ON + SEEDED_LOAN + POWER_LOAN
    _ = (checkout / MOVIE_PROGRESS).write_text(
        declarations.replace(before, after), encoding="utf-8"
    )
    _ = (checkout / LOCK).write_text(
        POWER_LOCK.replace(before, after), encoding="utf-8"
    )
    git_ok(checkout, "add", MOVIE_PROGRESS, LOCK)
    path = tmp_path / "played.toml"
    write_receipt(path, checkout, DETAIL.replace(before, after, 1))
    assert measurement(checkout, path).get("alone") is None


def test_seeded_runs_alone_supply_neither_reach_nor_credit(
    checkout: Path,
    tmp_path: Path,
) -> None:
    _ = (checkout / MOVIE_PROGRESS).write_text(
        (POWER_ON + SEEDED_LOAN + POWER_LOAN).replace(
            'origin = "power-on"', 'origin = "seeded"'
        ),
        encoding="utf-8",
    )
    git_ok(checkout, "add", MOVIE_PROGRESS)
    path = tmp_path / "played.toml"
    write_receipt(path, checkout, DETAIL)
    data = measurement(checkout, path)
    assert (
        data.get("reach") is data.get("alone") is data.get("borrowed") is None
    )


class Overview(TypedDict, closed=True):
    movieFrames: int
    stretches: FrozenList[FrozenOrderedDict[str, str | int]]
    window: int
    files: FrozenList[FrozenOrderedDict[str, str | int | bool]]


SCC: Final = """#!/bin/sh
cat <<'CSV'
Language,Provider,Lines,Code,Comments,Blanks
Rust,crates/game/src/lib.rs,3,2,1,0
CSV
"""
WORKSPACE: Final = FrozenOrderedDict.of({
    "Cargo.toml": '[workspace]\nmembers = ["crates/*"]\nresolver = "2"',
    "crates/game/Cargo.toml": '[package]\nname = "game"\nedition = "2021"',
    "crates/game/src/lib.rs": "// one\nfn a() {}\nfn b() {}\n",
})


def commit(root: Path, message: str) -> None:
    git_ok(root, "add", ".")
    git_ok(
        root,
        "-c",
        "user.name=Test",
        "-c",
        "user.email=test@example.com",
        "commit",
        "-qm",
        message,
        "--no-gpg-sign",
    )


def test_the_project_page_joins_the_movie_the_stretches_and_the_code_map(
    checkout: Path,
    tmp_path: Path,
) -> None:
    for name, text in WORKSPACE.items():
        path = checkout / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text(text, encoding="utf-8")
    locked = run("cargo", "generate-lockfile", "--offline", cwd=str(checkout))
    assert locked.returncode == 0, locked.stderr
    commit(checkout, "Add the workspace")
    source = checkout / "crates/game/src/lib.rs"
    _ = source.write_text("fn a() {}\nfn b() {}\n", encoding="utf-8")
    commit(checkout, "Change the library")
    scc = tmp_path / "scc"
    _ = scc.write_text(SCC, encoding="utf-8")
    scc.chmod(0o755)
    document = project(checkout, scc=f"{scc}")
    data = Json(Overview).parse(document)
    assert isinstance(data, Ok)
    assert data.value == FrozenOrderedDict.of({
        "movieFrames": 9,
        "stretches": FrozenList((
            FrozenOrderedDict.of({
                "name": "First",
                "first": 1,
                "last": 4,
                "held": 4,
                "issue": 1,
            }),
        )),
        "window": WINDOW,
        "files": FrozenList((
            FrozenOrderedDict.of({
                "path": "crates/game/src/lib.rs",
                "lines": 2,
                "tests": False,
                "changes": 2,
            }),
        )),
    })
