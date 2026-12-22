import os
import sys
from pathlib import Path
from typing import Final

from checks.base.pin_files import STANDALONE
from checks.runtime.installed_tools import (
    StandaloneTools,
    read_pins,
)
from std.result import Ok, catching

from sm_tools.core.repository.data import RepositoryDataError
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.repository_data import read

STANDARDS_ENV: Final = "STANDARDS"


def standalone_version(standards: Path, name: str) -> str | None:
    match catching(OSError, RepositoryDataError)(read)(
        standards / STANDALONE, schema=StandaloneTools
    ):
        case Ok({"tools": tools}) if tool := tools.get(name):
            return tool.get("version")
        case _:
            return None


def main() -> None:
    match os.environ.get(STANDARDS_ENV):
        case None:
            raise KeyError(STANDARDS_ENV)
        case directory:
            standards = Path(directory)
    pins = decoded(read_pins(standards), str(standards), refusal=SystemExit)
    _ = sys.stdout.writelines(
        f"{name}={value}\n" for name, value in pins.versions().items()
    )
