from pathlib import Path
from typing import Final

from sm_tools.shell.io import perform_io

LOCK: Final = "Cargo.lock"


def checkout_of(source: Path) -> Path:
    for folder in perform_io(source.resolve).parents:
        if (folder / LOCK).is_file():
            return folder
    message = f"No {LOCK} above {source}"
    raise FileNotFoundError(message)


ROOT: Final = checkout_of(Path(__file__))
