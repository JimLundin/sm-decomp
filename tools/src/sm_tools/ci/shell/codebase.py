from argparse import ArgumentParser
from dataclasses import asdict
from json import dumps
from pathlib import Path
from typing import final

from std.collections import FrozenOrderedDict

from sm_tools.ci.core.codebase import held_alone, percent
from sm_tools.repository.shell.progress import (
    read_admitted,
    read_movie,
    read_progress,
)
from sm_tools.shell.decoding import command_text
from sm_tools.shell.process import output, streamed


def snapshot(root: Path) -> str:
    progress = read_progress(root)
    admitted = read_admitted(root)
    _, alone = held_alone(progress, admitted=admitted)
    movie = read_movie(root, progress.movie)
    total = movie.get("frames")
    reach = progress.consecutive_frames
    measured = any(run.power_on for run in progress.runs)
    example = next(
        (entry for entry in admitted if entry.kind == "borrowed"), None
    )
    return dumps(
        FrozenOrderedDict.of({
            "borrowed": FrozenOrderedDict.of({
                "item": example.item,
                "issues": example.issues,
            })
            if example
            else None,
            "milestone": progress.name,
            "movieFrames": total,
            "milestoneFrames": progress.total,
            "reach": reach if measured else None,
            "reachPercent": percent(reach, total=total)
            if measured and total
            else None,
            "alone": alone if measured else None,
            "alonePercent": percent(alone, total=progress.total)
            if measured and progress.total
            else None,
            "stop": asdict(progress.stop) if progress.stop else None,
        }),
        default=dict,
    )


@final
class Arguments:
    destination: Path = Path()


def main() -> int:
    parser = ArgumentParser(description="Build the static replay dashboard.")
    _ = parser.add_argument("destination", type=Path)
    arguments = parser.parse_args(namespace=Arguments())
    site = arguments.destination.resolve()
    cwd = Path.cwd()
    revision_root = output("git", "rev-parse", "--show-toplevel", cwd=cwd)
    root = Path(command_text(revision_root, "git", root=cwd).strip())
    dashboard = root / "dashboard"
    status = streamed(
        "npm", "run", "build", "--", "--outDir", str(site), cwd=dashboard
    )
    if status:
        return status
    destination = site / "replay.json"
    _ = destination.write_text(snapshot(root) + "\n", encoding="utf-8")
    return 0
