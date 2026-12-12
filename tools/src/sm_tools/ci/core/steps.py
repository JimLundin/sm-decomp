from dataclasses import dataclass
from typing import Final, final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedSet

USAGE: Final = """usage: ci-steps verify | run | summary | receipts | current
       ci-steps prune-caches FAMILY KEY

The logic of CI's run steps (.github/workflows/ci.yml and its actions), so each step runs one
command. Each reads the runner's environment (RUNNER_TEMP, STANDARDS, GITHUB_OUTPUT, ...).

verify: on a scheduled run, marks every check missing and the ROM needed. Otherwise runs the
  standards' checks verify, keeps its lines in RUNNER_TEMP/verify.jsonl, and writes how many checks
  lack a pass and whether a ROM check (replay, content-tests or faults) is among them to
  GITHUB_OUTPUT.
run: runs the standards' checks run and keeps its lines in RUNNER_TEMP/run.jsonl.
summary: names each failed check with its reason and says how to reproduce the run.
receipts: downloads main's newest unexpired runner receipts and names their folder in GITHUB_ENV.
current: writes current=true to GITHUB_OUTPUT when GITHUB_SHA is still main's head.
prune-caches: deletes the cache family's caches on main created before the cache KEY."""
UNPROVEN: Final = "unproven"
CHECK_RECORD: Final = "check"
FAILED: Final = FrozenOrderedSet(("failed", "unproven"))
ROM_CHECKS: Final = FrozenOrderedSet(("replay", "content-tests", "faults"))
SCHEDULED: Final = "missing=all\nrom=true\n"
RECEIPTS: Final = "runner-receipts"
MAIN: Final = "main"


@final
@dataclass(frozen=True, slots=True)
class Reason:
    text: str = ""
    fix: str | None = None


@final
@dataclass(frozen=True, slots=True)
class Unit:
    check: str = ""
    status: str = ""
    language: str = ""
    scope: str = ""
    reason: Reason | None = None
    record: str = ""

    def summary(self) -> str:
        told = f": {self.reason.text}" if self.reason is not None else ""
        fix = (
            f"; {self.reason.fix}"
            if self.reason is not None and self.reason.fix
            else ""
        )
        return f"{self.language} {self.check} {self.scope} {self.status}{told}{fix}"


@final
@dataclass(frozen=True, slots=True)
class Cache:
    id: int
    key: str
    created_at: str


@final
@dataclass(frozen=True, slots=True)
class Artifact:
    id: int
    expired: bool
    branch: str | None


@final
@dataclass(frozen=True, slots=True)
class Verified:
    missing: int
    rom: bool

    def outputs(self) -> str:
        rom = "rom=true\n" if self.rom else ""
        return f"missing={self.missing}\n{rom}"


def verified(found: Sequence[Unit]) -> Verified:
    unproven = FrozenList(
        unit.check for unit in found if unit.status == UNPROVEN
    )
    rom = any(check in ROM_CHECKS for check in unproven)
    return Verified(len(unproven), rom)


def verify_error(status: int, found: Sequence[Unit]) -> str | None:
    if status == 0 or verified(found).missing:
        return None
    return (
        f"::error::checks verify failed without naming a missing check"
        f" (status {status})"
    )


def failed(found: Sequence[Unit]) -> FrozenList[str]:
    return FrozenList(unit.summary() for unit in found if unit.status in FAILED)


def checks_command(standards: str, *arguments: str) -> FrozenList[str]:
    return FrozenList((
        "uv",
        "run",
        "--frozen",
        "-q",
        "--all-packages",
        "--project",
        f"{standards}/checks",
        "python",
        "-I",
        "-m",
        "checks",
        *arguments,
    ))


def stale_caches(caches: Sequence[Cache], key: str) -> FrozenList[int]:
    saved = next(
        (cache.created_at for cache in caches if cache.key == key), None
    )
    if saved is None:
        return FrozenList()
    return FrozenList(cache.id for cache in caches if cache.created_at < saved)


def from_main(artifact: Artifact) -> bool:
    return not artifact.expired and artifact.branch == MAIN


def latest_receipts(artifacts: Sequence[Artifact]) -> int | None:
    return next((found.id for found in artifacts if from_main(found)), None)


def reproduce(sha: str, run_id: str) -> str:
    return f"Reproduce {sha} with gh run rerun {run_id} --failed"
