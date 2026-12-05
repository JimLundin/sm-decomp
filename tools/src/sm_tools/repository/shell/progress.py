lazy from pathlib import Path

lazy from ordered import FrozenList

from sm_tools.repository.data import Domains, MovieProgress, MovieSeeds
from sm_tools.repository.progress import measure, owned
from sm_tools.shell.repository_data import RepositoryDataError, read
lazy from sm_tools.repository.data import Milestone, RoomSeedRow
lazy from sm_tools.repository.progress import Owned, Progress

MOVIE_PROGRESS = "scenarios/replay/movie-progress.toml"


def _room_index(seed: RoomSeedRow, capture: str) -> int | None:
    captures = seed.get("capture")
    match captures.get(capture):
        case {"room_index": room}:
            return room
        case _:
            return None


def _end_frame(root: Path, milestone: Milestone) -> int:
    capture, index = milestone.ends.split(":")
    wanted = int(index)
    path = root / "movies" / f"room-seeds-{milestone.movie}.toml"
    frame = next(
        (
            seed.get("movie_frame")
            for seed in read(path, MovieSeeds).get("seed")
            if _room_index(seed, capture) == wanted
        ),
        None,
    )
    if frame is None:
        message = f"{path}: missing seed {milestone.ends}"
        raise RepositoryDataError(message)
    return frame


def read_progress(root: Path) -> Progress:
    path = root / "docs/architecture/domains.toml"
    match read(path, Domains):
        case {"milestone": milestone}:
            pass
        case _:
            message = f"{path}: missing milestone"
            raise RepositoryDataError(message)
    movie = read(root / MOVIE_PROGRESS, MovieProgress)
    return measure(
        milestone, _end_frame(root, milestone), movie.stretch, movie.run
    )


def read_owned(root: Path) -> FrozenList[Owned]:
    return owned(read(root / MOVIE_PROGRESS, MovieProgress).admitted)
