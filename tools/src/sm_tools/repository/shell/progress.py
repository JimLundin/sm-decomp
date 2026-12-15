from typing import Final
lazy from pathlib import Path

from std.collections import FrozenList
lazy from std.collections import OrderedSequence

from sm_tools.repository.core.progress import (
    by_tag,
    measure,
    owned,
    stretch_gap,
    unowned,
)
from sm_tools.shell.repository_data import (
    Domains,
    MovieManifest,
    MovieProgress,
    MovieSeeds,
    RepositoryDataError,
    admission_of,
    milestone_of,
    read,
    run_of,
    stretch_of,
)
lazy from sm_tools.repository.core.data import Admitted, Milestone
lazy from sm_tools.repository.core.progress import Owned, Progress, Tagged
lazy from sm_tools.shell.repository_data import MovieRow, RoomSeedRow

MOVIE_PROGRESS: Final = "scenarios/replay/movie-progress.toml"


def _room_index(seed: RoomSeedRow, *, capture: str) -> int | None:
    captures = seed.get("capture")
    match captures.get(capture):
        case {"room_index": room}:
            return room
        case _:
            return None


def _end_frame(root: Path, *, milestone: Milestone) -> int:
    capture, index = milestone.ends.split(":")
    wanted = int(index)
    path = root / "movies" / f"room-seeds-{milestone.movie}.toml"
    frame = next(
        (
            seed.get("movie_frame")
            for seed in read(path, schema=MovieSeeds).get("seed")
            if _room_index(seed, capture=capture) == wanted
        ),
        None,
    )
    if frame is None:
        message = f"{path}: missing seed {milestone.ends}"
        raise RepositoryDataError(message=message)
    return frame


def read_movie(root: Path, movie: str) -> MovieRow:
    path = root / "movies/manifest.toml"
    rows = read(path, schema=MovieManifest).get("movies")
    match FrozenList(row for row in rows if row.get("id") == movie):
        case [row]:
            return row
        case matches:
            message = f"{path}: expected one movie with id {movie!r}, found {len(matches)}"
            raise RepositoryDataError(message=message)


def read_progress(root: Path) -> Progress:
    path = root / "docs/architecture/domains.toml"
    match read(path, schema=Domains):
        case {"milestone": row}:
            pass
        case _:
            message = f"{path}: missing milestone"
            raise RepositoryDataError(message=message)
    movie = read(root / MOVIE_PROGRESS, schema=MovieProgress)
    milestone = milestone_of(row)
    total = _end_frame(root, milestone=milestone)
    stretches = FrozenList(map(stretch_of, movie.get("stretch")))
    gap = stretch_gap(stretches, total=total)
    if gap is not None:
        message = f"{root / MOVIE_PROGRESS}: {gap}"
        raise RepositoryDataError(message=message)
    return measure(
        milestone,
        total=total,
        stretches=stretches,
        runs=FrozenList(map(run_of, movie.get("run"))),
    )


def read_admitted(root: Path) -> FrozenList[Admitted]:
    path = root / MOVIE_PROGRESS
    movie = read(path, schema=MovieProgress)
    admitted = FrozenList(
        map(admission_of, movie.get("admitted", FrozenList()))
    )
    for entry in admitted:
        why = unowned(entry)
        if why is not None:
            message = f"{path}: {entry.item}: {why}"
            raise RepositoryDataError(message=message)
    return admitted


def read_owned(root: Path) -> OrderedSequence[Owned]:
    return owned(read_admitted(root))


def read_by_tag(root: Path) -> OrderedSequence[Tagged]:
    return by_tag(read_admitted(root))
