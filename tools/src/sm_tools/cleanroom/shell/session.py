import socket
from functools import partial
from pathlib import Path
from socket import AF_UNIX, SOCK_STREAM
from typing import Final, final
lazy from collections.abc import Sequence
lazy from typing import TextIO

import msgspec
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record

from sm_tools.cleanroom.core.admission import DENY, edges, missing_rows
from sm_tools.cleanroom.core.box_relay import ScanFile
from sm_tools.cleanroom.core.export import CLEAN
from sm_tools.cleanroom.core.session import (
    SOCKET,
    TOOLS,
    name_hits,
    reply_body,
    request_body,
    scan_post,
    test_failures,
    test_verdict,
)
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    accepted,
    output,
    read_text,
)
from sm_tools.cleanroom.shell.rules import (
    UnreadableError,
    check,
    deny,
    load_policy,
    manifest,
)
from sm_tools.shell import process
lazy from sm_tools.repository.core.cargo_manifest import Manifest

CHUNK: Final = 65536
CARGO_STEPS: Final = FrozenOrderedDict({
    "fmt": ("fmt", "--check"),
    "clippy": (
        "clippy",
        "--workspace",
        "--all-targets",
        "--",
        "-D",
        "warnings",
    ),
    "tests": ("test", "--workspace"),
})
USAGE: Final = "usage: cleanroom test"


def manifests(root: Path) -> FrozenOrderedDict[str, Manifest]:
    return FrozenOrderedDict(
        (entry.name, manifest(entry / "Cargo.toml"))
        for entry in sorted((root / CLEAN).iterdir())
        if (entry / "Cargo.toml").is_file()
    )


def received(connection: socket.socket) -> bytes:
    return b"".join(iter(partial(connection.recv, CHUNK), b""))


def post(path: Path, *, body: bytes) -> bytes:
    try:
        with socket.socket(AF_UNIX, SOCK_STREAM) as connection:
            connection.connect(str(path))
            connection.sendall(scan_post(body))
            return received(connection)
    except OSError as error:
        message = f"the clean-room scan's socket {path}: {error}"
        raise CleanroomError(message) from error


def changed_files() -> FrozenList[str]:
    root = next(
        iter(
            output(("git", "rev-list", "--max-parents=0", "HEAD")).splitlines()
        ),
        "",
    )
    changed = output((
        "git",
        "diff",
        "--name-only",
        "--no-renames",
        "--diff-filter=d",
        root,
        "--",
        CLEAN,
    ))
    untracked = output((
        "git",
        "ls-files",
        "--others",
        "--exclude-standard",
        "--",
        CLEAN,
    ))
    return FrozenList((*changed.splitlines(), *untracked.splitlines()))


def new_names(path: Path) -> tuple[str, int]:
    changed = changed_files()
    if not changed:
        return "", 0
    files = FrozenList(
        ScanFile(path=name, head=read_text(Path(name))) for name in changed
    )
    reply = accepted(reply_body(post(path, body=request_body(files))))
    return accepted(name_hits(reply))


def cargo_status(args: Sequence[str]) -> int:
    try:
        return process.inherited(("cargo", *args))
    except OSError:
        return 1


@final
@record
class Findings:
    said: str
    rules: int
    names: int


def findings(trusted: Path, *, path: Path) -> Findings:
    here = Path()
    found = check(here, policy=load_policy(trusted))
    rules = "".join(f"{finding.text()}\n" for finding in found)
    names, hits = new_names(path)
    rows = accepted(
        missing_rows(deny(trusted / DENY), wanted=edges(manifests(here)))
    )
    added = "".join(f"{edge.text()}: the import adds it\n" for edge in rows)
    return Findings(said=f"{rules}{names}{added}", rules=len(found), names=hits)


def test(out: TextIO, *, trusted: Path, path: Path) -> tuple[str, bool]:
    found = findings(trusted, path=path)
    _ = out.write(found.said)
    out.flush()
    statuses = FrozenOrderedDict(
        (label, cargo_status(args)) for label, args in CARGO_STEPS.items()
    )
    return test_verdict(
        test_failures(found.rules, names=found.names, statuses=statuses)
    )


def main(args: Sequence[str], *, out: TextIO, err: TextIO) -> int:
    if FrozenList(args) != FrozenList(("test",)):
        _ = err.write(f"{USAGE}\n")
        return 2
    try:
        said, failed = test(out, trusted=Path(TOOLS), path=Path(SOCKET))
    except (
        OSError,
        ValueError,
        UnreadableError,
        msgspec.MsgspecError,
    ) as error:
        _ = err.write(f"{error}\n")
        return 2
    _ = out.write(said)
    return int(failed)
