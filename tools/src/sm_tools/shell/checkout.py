from pathlib import Path
from typing import Final

LOCK: Final = "Cargo.lock"
(ROOT,) = (
    folder
    for folder in Path(__file__).resolve().parents
    if (folder / LOCK).is_file()
)
