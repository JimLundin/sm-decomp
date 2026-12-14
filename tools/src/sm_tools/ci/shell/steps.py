import io
import os
import sys
import zipfile
from dataclasses import dataclass
from pathlib import Path
lazy from collections.abc import Sequence

from ordered.types import FrozenList
from pydantic import ConfigDict, with_config
from pydantic.alias_generators import to_camel
from std.decode import decoded_json
from std.result import Err, Ok

from sm_tools.ci.core.steps import (
    LANGUAGES,
    RECEIPTS,
    SCHEDULED,
    USAGE,
    Artifact,
    Cache,
    Unit,
    checks_command,
    gate_command,
    latest_receipts,
    project_arguments,
    reproduce,
    runs_ignored_tests,
    stale_caches,
    verified,
    verify_error,
)
from sm_tools.ci.shell.replay_data import supplied
from sm_tools.shell.decoding import decoded, json_bytes
from sm_tools.shell.process import checked, logged, run

STEP = "step"
VERIFY = "--verify"


@with_config(ConfigDict(alias_generator=to_camel))
@dataclass(frozen=True, slots=True)
class CacheRecord:
    id: int
    key: str
    created_at: str


@dataclass(frozen=True, slots=True)
class RunRecord:
    head_branch: str | None = None


@dataclass(frozen=True, slots=True)
class ArtifactRecord:
    id: int
    expired: bool = False
    workflow_run: RunRecord = RunRecord()


@dataclass(frozen=True, slots=True)
class ArtifactListing:
    artifacts: Sequence[ArtifactRecord] = ()


def variable(name: str) -> str:
    return os.environ.get(name, "")


def temp(name: str) -> Path:
    return Path(variable("RUNNER_TEMP")) / name


def appended(name: str, text: str) -> None:
    with Path(variable(name)).open("a", encoding="utf-8") as file:
        _ = file.write(text)


def unit_of(line: str) -> Unit | None:
    match decoded_json(line, schema=Unit):
        case Ok(unit):
            return unit
        case Err():
            return None


def units(log: str) -> FrozenList[Unit]:
    return FrozenList(
        unit
        for line in log.splitlines()
        if line.startswith("{") and (unit := unit_of(line)) is not None
    )


def verify_log(language: str) -> str:
    project = project_arguments(language, variable("RUST_CHECKS"), None)
    command = gate_command(
        variable("STANDARDS"), language, (STEP, VERIFY), project
    )
    done = run(command)
    log = (done.stdout + done.stderr).decode("utf-8", errors="replace")
    print(log, end="")
    error = verify_error(language, done.status, units(log))
    if error is not None:
        raise SystemExit(error)
    return log


def verify() -> int:
    if variable("TIER") != STEP:
        appended("GITHUB_OUTPUT", SCHEDULED)
        return 0
    logs = "".join(verify_log(language) for language in LANGUAGES)
    _ = temp("verify.jsonl").write_text(logs, encoding="utf-8")
    appended("GITHUB_OUTPUT", verified(units(logs)).outputs())
    return 0


def gate(language: str) -> int:
    if runs_ignored_tests(language, variable("RUST_CHECKS")):
        return supplied(lambda: gated(language))
    return gated(language)


def gated(language: str) -> int:
    base = os.environ.get("DUPLICATION_BASE")
    project = project_arguments(language, variable("RUST_CHECKS"), base)
    tier = FrozenList(variable("TIER").split())
    command = gate_command(variable("STANDARDS"), language, tier, project)
    log = temp(f"{language}.jsonl")
    status = logged(command, log)
    print(log.read_text(encoding="utf-8", errors="replace"), end="")
    return status


def summary() -> int:
    for language in LANGUAGES:
        results = temp(f"{language}.jsonl")
        if results.is_file():
            command = checks_command(
                variable("STANDARDS"), "summary", str(results)
            )
            done = run(command, capture_stderr=False)
            print(done.stdout.decode("utf-8", errors="replace"), end="")
    print(reproduce(variable("GITHUB_SHA"), variable("GITHUB_RUN_ID")))
    return 0


def api(path: str, *arguments: str) -> bytes:
    return checked((
        "gh",
        "api",
        f"repos/{variable('GITHUB_REPOSITORY')}/{path}",
        *arguments,
    ))


def artifacts(listing: bytes) -> FrozenList[Artifact]:
    found = json_bytes(listing, ArtifactListing)
    entries = decoded(found, "ci-steps: the artifact listing", SystemExit)
    return FrozenList(
        Artifact(found.id, found.expired, found.workflow_run.head_branch)
        for found in entries.artifacts
    )


def receipts() -> int:
    folder = temp("receipts")
    folder.mkdir(parents=True, exist_ok=True)
    listing = api(f"actions/artifacts?name={RECEIPTS}&per_page=100")
    found = latest_receipts(artifacts(listing))
    if found is not None:
        archive = api(f"actions/artifacts/{found}/zip")
        with zipfile.ZipFile(io.BytesIO(archive)) as zipped:
            zipped.extractall(folder)
    appended("GITHUB_ENV", f"RECEIPTS={folder}\n")
    return 0


def current() -> int:
    head = api("git/ref/heads/main", "--jq", ".object.sha")
    if head.decode().strip() == variable("GITHUB_SHA"):
        appended("GITHUB_OUTPUT", "current=true\n")
    return 0


def caches(listing: bytes) -> FrozenList[Cache]:
    listed = json_bytes(listing, Sequence[CacheRecord])
    entries = decoded(listed, "ci-steps: the cache listing", SystemExit)
    return FrozenList(
        Cache(found.id, found.key, found.created_at) for found in entries
    )


def prune_caches(family: str, key: str) -> int:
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
    for stale in stale_caches(caches(listing), key):
        _ = checked(("gh", "cache", "delete", str(stale)))
    return 0


def usage() -> int:
    print(USAGE, file=sys.stderr)
    return 2


def main() -> int:
    match FrozenList(sys.argv[1:]):
        case ["verify"]:
            status = verify()
        case ["gate", "rust" | "python" as language]:
            status = gate(language)
        case ["summary"]:
            status = summary()
        case ["receipts"]:
            status = receipts()
        case ["current"]:
            status = current()
        case ["prune-caches", family, key]:
            status = prune_caches(family, key)
        case _:
            status = usage()
    return status
