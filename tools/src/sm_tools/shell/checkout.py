from pathlib import Path

LOCK = "Cargo.lock"
(ROOT,) = (
    folder
    for folder in Path(__file__).resolve().parents
    if (folder / LOCK).is_file()
)
