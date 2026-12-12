import socket
from pathlib import Path
lazy from collections.abc import Sequence
lazy from typing import TextIO

import msgspec
from std.collections import FrozenList, FrozenOrderedDict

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

CHUNK = 65536
CARGO_STEPS = FrozenOrderedDict({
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
USAGE = "usage: cleanroom test"


def manifests(root: Path) -> FrozenOrderedDict[str, Manifest]:
    return FrozenOrderedDict(
        (entry.name, manifest(entry / "Cargo.toml"))
        for entry in sorted((root / CLEAN).iterdir())
        if (entry / "Cargo.toml").is_file()
    )


def received(connection: socket.socket) -> bytes:
    reply = b""
    while chunk := connection.recv(CHUNK):
        reply += chunk
    return reply


def post(path: Path, body: bytes) -> bytes:
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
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
        ScanFile(name, read_text(Path(name))) for name in changed
    )
    reply = accepted(reply_body(post(path, request_body(files))))
    return accepted(name_hits(reply))


def cargo_status(args: Sequence[str]) -> int:
    try:
        return process.inherited(("cargo", *args))
    except OSError:
        return 1


def findings(trusted: Path, path: Path) -> tuple[str, int, int]:
    here = Path()
    found = check(here, load_policy(trusted))
    rules = "".join(f"{finding.text()}\n" for finding in found)
    names, hits = new_names(path)
    rows = accepted(missing_rows(deny(trusted / DENY), edges(manifests(here))))
    added = "".join(f"{edge.text()}: the import adds it\n" for edge in rows)
    return f"{rules}{names}{added}", len(found), hits


def test(out: TextIO, trusted: Path, path: Path) -> tuple[str, bool]:
    said, rules, hits = findings(trusted, path)
    _ = out.write(said)
    out.flush()
    statuses = FrozenOrderedDict(
        (label, cargo_status(args)) for label, args in CARGO_STEPS.items()
    )
    return test_verdict(test_failures(rules, hits, statuses))


def main(args: Sequence[str], out: TextIO, err: TextIO) -> int:
    if list(args) != ["test"]:
        _ = err.write(f"{USAGE}\n")
        return 2
    try:
        said, failed = test(out, Path(TOOLS), Path(SOCKET))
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
