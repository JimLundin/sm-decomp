import sys
from dataclasses import asdict
from json import dumps
from os import environ
from pathlib import Path
from typing import Annotated, Final, NotRequired, TypedDict, final

import standards_cli.arguments
from standards_cli.schema import Positional
from std.codec import TomlValue
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
from std.result import Ok
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.codebase import (
    commit_rows,
    frontier_rows,
    percent,
    stretch_rows,
)
from sm_tools.shell.application.decoding import command_text, toml_bytes
from sm_tools.shell.application.io import current_directory
from sm_tools.shell.application.process import output, streamed
from sm_tools.shell.application.repository.progress import (
    read_movie,
    read_progress,
)
from sm_tools.shell.interfaces.ci.measurements import dependency_summary
from sm_tools.shell.interfaces.ci.played_evidence import read_credit
from sm_tools.shell.interfaces.run_context import receipt_path

HISTORY: Final = 30
PROGRESS_FILES: Final = (
    "scenarios/replay/played.toml",
    "scenarios/replay/movie-progress.toml",
)
POWER_ON: Final = "power-on"
PROFILE: Final = "dashboard/code-map.toml"
LIBRARIAN: Final = "librarian"


class PastRun(TypedDict, extra_items=TomlValue):
    held: NotRequired[int]
    origin: NotRequired[str]
    power_on: NotRequired[bool]


class PastProgress(TypedDict, extra_items=TomlValue):
    run: NotRequired[FrozenList[PastRun]]


def _git(root: Path, *arguments: str) -> str:
    return command_text(output("git", *arguments, cwd=root), "git", root=root)


def _reached(document: str) -> int:
    match toml_bytes(document, schema=PastProgress):
        case Ok(progress):
            return max(
                (
                    run.get("held", 0)
                    for run in progress.get("run", FrozenList())
                    if run.get("power_on") or run.get("origin") == POWER_ON
                ),
                default=0,
            )
        case _:
            return 0


def frontier(root: Path) -> OrderedSequence[tuple[str, int]]:
    revisions = (
        (name, *line.split())
        for name in PROGRESS_FILES
        for line in _git(
            root,
            "log",
            "--reverse",
            "--diff-filter=AM",
            "--format=%H %cs",
            "--",
            name,
        ).splitlines()
    )
    return FrozenList(
        (day, _reached(_git(root, "show", f"{revision}:{name}")))
        for name, revision, day in revisions
    )


def snapshot(root: Path, *, receipt: Path | None = None) -> str:
    progress = read_progress(root)
    movie = read_movie(root, progress.movie)
    total = movie.get("frames")
    reach = progress.consecutive_frames
    proof = read_credit(
        root,
        progress,
        receipt=receipt
        if receipt is not None
        else receipt_path(
            "played", root=root, environment=FrozenOrderedDict.of(environ)
        ),
    )
    alone = proof.alone if proof is not None else None
    return dumps(
        FrozenOrderedDict.of({
            "borrowed": FrozenList(
                FrozenOrderedDict.of({
                    "item": entry.item,
                    "issues": entry.issues,
                })
                for entry in proof.borrowed
            )
            if proof is not None
            else None,
            "masked": proof.masked if proof is not None else None,
            "milestone": progress.name,
            "movieFrames": total,
            "milestoneFrames": progress.total,
            "reach": reach,
            "reachPercent": percent(reach, total=total)
            if reach is not None and total
            else None,
            "alone": alone,
            "alonePercent": percent(alone, total=progress.total)
            if alone is not None and progress.total
            else None,
            "stop": asdict(progress.stop) if progress.stop else None,
        }),
        default=dict,
    )


def project(root: Path) -> str:
    progress = read_progress(root)
    movie = read_movie(root, progress.movie)
    reach = progress.consecutive_frames or 0
    days = _git(root, "log", f"--since={HISTORY} days ago", "--format=%cs")
    return dumps(
        FrozenOrderedDict.of({
            "movieFrames": movie.get("frames"),
            "stretches": stretch_rows(progress.stretches, reach=reach),
            "frontier": frontier_rows(frontier(root)),
            "history": HISTORY,
            "commits": commit_rows(days),
        }),
        default=dict,
    )


def code_graph(root: Path, *, librarian: str = LIBRARIAN) -> str:
    mapped = output(
        librarian,
        "map",
        "--build-index",
        "--graph",
        "file",
        "--profile",
        str(root / PROFILE),
        cwd=root,
    )
    graph = command_text(mapped, librarian, root=root)
    if environ.get("GITHUB_ACTIONS") == "true":
        dependency_summary(mapped.stderr.decode(errors="replace").splitlines())
    return graph


@final
@record
class Arguments:
    destination: Annotated[Path, Positional()]


def main() -> int:
    parser = standards_cli.arguments.build(
        Arguments,
        program="codebase-report",
        description="Build the static replay dashboard.",
    )
    arguments = parser.parse(sys.argv[1:])
    site = arguments.destination.resolve()
    cwd = current_directory()
    revision_root = output("git", "rev-parse", "--show-toplevel", cwd=cwd)
    root = Path(command_text(revision_root, "git", root=cwd).strip())
    replay = snapshot(root)
    dashboard = root / "dashboard"
    if status := streamed(
        "npm", "run", "build", "--", "--outDir", str(site), cwd=dashboard
    ):
        return status
    documents = FrozenOrderedDict.of({
        "replay.json": replay,
        "project.json": project(root),
        "graph.json": code_graph(root),
    })
    for name, document in documents.items():
        _ = (site / name).write_text(document + "\n", encoding="utf-8")
    return 0
