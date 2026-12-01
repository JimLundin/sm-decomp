lazy from pathlib import Path

from sm_tools.repository.data import Domains, MovieSeeds, Played, Stretches
from sm_tools.repository.progress import measure
from sm_tools.shell.repository_data import RepositoryDataError, read
lazy from sm_tools.repository.data import Milestone
lazy from sm_tools.repository.progress import Progress


def _end_frame(root: Path, milestone: Milestone) -> int:
    capture, index = milestone["ends"].split(":")
    wanted = int(index)
    path = root / "movies" / f"room-seeds-{milestone['movie']}.toml"
    for seed in read(path, MovieSeeds)["seed"]:
        entry = seed["capture"].get(capture)
        if entry is not None and entry["room_index"] == wanted:
            return seed["movie_frame"]
    message = f"{path}: missing seed {milestone['ends']}"
    raise RepositoryDataError(message)


def read_progress(root: Path) -> Progress:
    path = root / "docs/architecture/domains.toml"
    milestone = read(path, Domains).get("milestone")
    if milestone is None:
        message = f"{path}: missing milestone"
        raise RepositoryDataError(message)
    return measure(
        milestone,
        _end_frame(root, milestone),
        read(root / "scenarios/replay/stretches.toml", Stretches)["stretch"],
        read(root / "scenarios/replay/played.toml", Played)["run"],
    )
