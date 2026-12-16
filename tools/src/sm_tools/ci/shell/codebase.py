from argparse import ArgumentParser
from dataclasses import asdict
from json import dumps
from pathlib import Path
from typing import final

from std.collections import FrozenOrderedDict

from sm_tools.ci.core.codebase import percent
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
    movie = read_movie(root, progress.movie)
    total = movie.get("frames")
    reach = progress.consecutive_frames
    example = next(
        (entry for entry in admitted if entry.kind == "borrowed"), None
    )
    independent_limit = 0 if example else progress.total
    alone = min(reach, independent_limit) if reach is not None else None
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
    if status := streamed(
        "npm", "run", "build", "--", "--outDir", str(site), cwd=dashboard
    ):
        return status
    destination = site / "replay.json"
    _ = destination.write_text(snapshot(root) + "\n", encoding="utf-8")
    return 0
