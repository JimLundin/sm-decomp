import os
from pathlib import Path
from tempfile import gettempdir


def scratch() -> Path:
    return Path(os.environ.get("TEMP") or gettempdir())
