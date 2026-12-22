import sys
from dataclasses import asdict
from json import dumps
from os import environ
from pathlib import Path
from typing import Annotated, final

import standards_cli.arguments
from standards_cli.schema import Positional
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.core.ci.codebase import percent
from sm_tools.shell.application.decoding import command_text
from sm_tools.shell.application.io import current_directory
from sm_tools.shell.application.process import output, streamed
from sm_tools.shell.application.repository.progress import (
    read_movie,
    read_progress,
)
from sm_tools.shell.interfaces.ci.played_evidence import read_credit
from sm_tools.shell.interfaces.run_context import receipt_path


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
    destination = site / "replay.json"
    _ = destination.write_text(replay + "\n", encoding="utf-8")
    return 0
