import sys
from pathlib import Path

from std.collections import FrozenList

from sm_tools.core.ci.video_write import writes
from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.ci.game_source import working_files


def main() -> int:
    root = Path(
        output("git", "rev-parse", "--show-toplevel", check=True)
        .stdout.decode()
        .strip()
    )
    findings = FrozenList.of(
        f"{path}:{write.line}: {write.kind} of Video.{write.field} outside the encoder or commit"
        for path, source in working_files(root).items()
        for write in writes(path, source)
    )
    for finding in findings:
        _ = sys.stderr.write(f"{finding}\n")
    return int(bool(findings))
