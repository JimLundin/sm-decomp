import os
import sys
from pathlib import Path

from checks.runtime.installed_tools import (
    STANDALONE,
    StandaloneTools,
    read_pins,
)
from std.result import Ok, catching

from sm_tools.shell.decoding import decoded
from sm_tools.shell.repository_data import RepositoryDataError, read


def standalone_version(standards: Path, name: str) -> str | None:
    document = catching(OSError, RepositoryDataError)(read)(
        standards / STANDALONE, schema=StandaloneTools
    )
    match document:
        case Ok({"tools": tools}) if tool := tools.get(name):
            return tool.get("version")
        case _:
            return None


def main() -> None:
    standards = Path(os.environ["STANDARDS"])
    pins = decoded(read_pins(standards), str(standards), refusal=SystemExit)
    _ = sys.stdout.writelines(
        f"{name}={value}\n" for name, value in pins.versions().items()
    )


if __name__ == "__main__":
    main()
