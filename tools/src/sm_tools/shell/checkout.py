from pathlib import Path
from typing import Final

LOCK: Final = "Cargo.lock"


def checkout_of(source: Path) -> Path:
    for folder in source.resolve().parents:
        if (folder / LOCK).is_file():
            return folder
    message = f"No {LOCK} above {source}"
    raise FileNotFoundError(message)


ROOT: Final = checkout_of(Path(__file__))
