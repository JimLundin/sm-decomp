from pathlib import Path
from typing import Final

from sm_tools.shell.application.io import is_file, resolved

LOCK: Final = "Cargo.lock"


def checkout_of(source: Path) -> Path:
    for folder in resolved(source).parents:
        if is_file(folder / LOCK):
            return folder
    message = f"No {LOCK} above {source}"
    raise FileNotFoundError(message)


ROOT: Final = checkout_of(Path(__file__))
