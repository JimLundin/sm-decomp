import sys
from pathlib import Path

from std.collections import FrozenList

from sm_tools.ci.core.video_write import writes
from sm_tools.ci.shell.game_source import working_files
from sm_tools.shell.process import output


def main() -> int:
    root = Path(
        output("git", "rev-parse", "--show-toplevel", check=True)
        .stdout.decode()
        .strip()
    )
    findings = FrozenList(
        f"{path}:{write.line}: {write.kind} of Video.{write.field} outside the encoder or commit"
        for path, source in working_files(root).items()
        for write in writes(path, source)
    )
    for finding in findings:
        _ = sys.stderr.write(f"{finding}\n")
    return int(bool(findings))
