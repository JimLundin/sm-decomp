import os
import sys
from io import BytesIO
from pathlib import Path
from typing import Final, final
from zipfile import ZipFile
lazy from collections.abc import Sequence

import msgspec
from std.collections import FrozenList
from std.record import record

from sm_tools.ci.core.steps import (
    CHECK_RECORD,
    RECEIPTS,
    SCHEDULED,
    USAGE,
    Artifact,
    Cache,
    Unit,
    checks_command,
    failed,
    latest_receipts,
    reproduce,
    stale_caches,
    verified,
    verify_error,
)
from sm_tools.shell.process import checked, logged, run

RUN_LOG: Final = "run.jsonl"


@final
class CacheRecord(msgspec.Struct, frozen=True, rename="camel"):
    id: int
    key: str
    created_at: str


@final
@record
class RunRecord:
    head_branch: str | None = None


@final
@record
class ArtifactRecord:
    id: int
    expired: bool = False
    workflow_run: RunRecord = RunRecord()


@final
@record
class ArtifactListing:
    artifacts: Sequence[ArtifactRecord] = ()


def variable(name: str) -> str:
    return os.environ.get(name, "")


def temp(name: str) -> Path:
    return Path(variable("RUNNER_TEMP")) / name


def appended(name: str, *, text: str) -> None:
    with Path(variable(name)).open("a", encoding="utf-8") as file:
        _ = file.write(text)


def unit_of(line: str) -> Unit | None:
    try:
        return msgspec.json.decode(line, type=Unit)
    except msgspec.DecodeError:
        return None


def check_unit(line: str) -> Unit | None:
    unit = unit_of(line) if line.startswith("{") else None
    return unit if unit is not None and unit.record == CHECK_RECORD else None


def units(log: str) -> FrozenList[Unit]:
    return FrozenList(
        unit
        for line in log.splitlines()
        if (unit := check_unit(line)) is not None
    )


def verify() -> int:
    if variable("SCHEDULED") == "true":
        appended("GITHUB_OUTPUT", text=SCHEDULED)
        return 0
    done = run(checks_command(variable("STANDARDS"), "verify"))
    log = (done.stdout + done.stderr).decode("utf-8", errors="replace")
    print(log, end="")
    found = units(log)
    error = verify_error(done.status, found=found)
    if error is not None:
        raise SystemExit(error)
    _ = temp("verify.jsonl").write_text(log, encoding="utf-8")
    appended("GITHUB_OUTPUT", text=verified(found).outputs())
    return 0


def checks_run() -> int:
    command = checks_command(variable("STANDARDS"), "run")
    log = temp(RUN_LOG)
    status = logged(command, log=log)
    print(log.read_text(encoding="utf-8", errors="replace"), end="")
    return status


def summary() -> int:
    results = temp(RUN_LOG)
    if results.is_file():
        log = results.read_text(encoding="utf-8", errors="replace")
        for line in failed(units(log)):
            print(line)
    print(reproduce(variable("GITHUB_SHA"), run_id=variable("GITHUB_RUN_ID")))
    return 0


def api(path: str, *arguments: str) -> bytes:
    return checked((
        "gh",
        "api",
        f"repos/{variable('GITHUB_REPOSITORY')}/{path}",
        *arguments,
    ))


def artifacts(listing: bytes) -> FrozenList[Artifact]:
    decoded = msgspec.json.decode(listing, type=ArtifactListing)
    return FrozenList(
        Artifact(
            id=found.id,
            expired=found.expired,
            branch=found.workflow_run.head_branch,
        )
        for found in decoded.artifacts
    )


def receipts() -> int:
    folder = temp("receipts")
    folder.mkdir(parents=True, exist_ok=True)
    listing = api(f"actions/artifacts?name={RECEIPTS}&per_page=100")
    found = latest_receipts(artifacts(listing))
    if found is not None:
        archive = api(f"actions/artifacts/{found}/zip")
        with ZipFile(BytesIO(archive)) as zipped:
            zipped.extractall(folder)
    appended("GITHUB_ENV", text=f"RECEIPTS={folder}\n")
    return 0


def current() -> int:
    head = api("git/ref/heads/main", "--jq", ".object.sha")
    if head.decode().strip() == variable("GITHUB_SHA"):
        appended("GITHUB_OUTPUT", text="current=true\n")
    return 0


def caches(listing: bytes) -> FrozenList[Cache]:
    decoded = msgspec.json.decode(listing, type=Sequence[CacheRecord])
    return FrozenList(
        Cache(id=found.id, key=found.key, created_at=found.created_at)
        for found in decoded
    )


def prune_caches(family: str, *, key: str) -> int:
    listing = checked((
        "gh",
        "cache",
        "list",
        "--ref",
        "refs/heads/main",
        "--key",
        family,
        "--limit",
        "100",
        "--json",
        "id,key,createdAt",
    ))
    for stale in stale_caches(caches(listing), key=key):
        _ = checked(("gh", "cache", "delete", str(stale)))
    return 0


def usage() -> int:
    print(USAGE, file=sys.stderr)
    return 2


def main() -> int:
    match FrozenList(sys.argv[1:]):
        case ["verify"]:
            status = verify()
        case ["run"]:
            status = checks_run()
        case ["summary"]:
            status = summary()
        case ["receipts"]:
            status = receipts()
        case ["current"]:
            status = current()
        case ["prune-caches", family, key]:
            status = prune_caches(family, key=key)
        case _:
            status = usage()
    return status
