from dataclasses import asdict
from json import dumps
from pathlib import Path

from std.collections import FrozenOrderedDict

from sm_tools.ci.core.codebase import held_alone, percent
from sm_tools.repository.shell.progress import (
    read_admitted,
    read_movie,
    read_progress,
)
from sm_tools.shell.process import streamed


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


def main() -> int:
    root = Path.cwd()
    dashboard = root / "dashboard"
    status = streamed("npm", "run", "build", cwd=dashboard)
    if status:
        return status
    destination = dashboard / "dist/replay.json"
    _ = destination.write_text(snapshot(root) + "\n", encoding="utf-8")
    return 0
