from dataclasses import dataclass
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedSet

USAGE = """usage: ci-steps verify | gate rust|python | summary | receipts | current
       ci-steps prune-caches FAMILY KEY

The logic of CI's run steps (.github/workflows/ci.yml and its actions), so each step runs one
command. Each reads the runner's environment (RUNNER_TEMP, STANDARDS, GITHUB_OUTPUT, ...).

verify: above the step tier, marks every unit missing and the ROM needed. Otherwise runs each
  gate's --verify, keeps its lines in RUNNER_TEMP/verify.jsonl, and writes how many units lack a pass
  and whether a ROM suite (replay, content-tests or faults) is among them to GITHUB_OUTPUT.
gate: runs the Rust or the Python gate at TIER and keeps its lines in RUNNER_TEMP/<lang>.jsonl.
  The Rust gate whose checks hold test-release runs the ignored tests, which read the installed
  replay data, so it runs with that data's witness environment.
summary: summarises each gate's failed units and says how to reproduce the run.
receipts: downloads main's newest unexpired runner receipts and names their folder in GITHUB_ENV.
current: writes current=true to GITHUB_OUTPUT when GITHUB_SHA is still main's head.
prune-caches: deletes the cache family's caches on main created before the cache KEY."""
UNPROVEN = "unproven"
ROM_SUITES = FrozenOrderedSet(("replay", "content-tests", "faults"))
SCHEDULED = "missing=all\nrom=true\n"
LANGUAGES = FrozenList(("rust", "python"))
PYTHON_PROJECT = "tools"
RUST_PROJECT = "."
RELEASE_TESTS = "test-release"
CHECKS = "--checks="
RECEIPTS = "runner-receipts"
MAIN = "main"


@dataclass(frozen=True, slots=True)
class Unit:
    unit: str = ""
    status: str = ""


@dataclass(frozen=True, slots=True)
class Cache:
    id: int
    key: str
    created_at: str


@dataclass(frozen=True, slots=True)
class Artifact:
    id: int
    expired: bool
    branch: str | None


@dataclass(frozen=True, slots=True)
class Verified:
    missing: int
    rom: bool

    def outputs(self) -> str:
        rom = "rom=true\n" if self.rom else ""
        return f"missing={self.missing}\n{rom}"


def verified(found: Sequence[Unit]) -> Verified:
    unproven = FrozenList(
        unit.unit for unit in found if unit.status == UNPROVEN
    )
    rom = any(unit in ROM_SUITES for unit in unproven)
    return Verified(len(unproven), rom)


def verify_error(
    language: str, status: int, found: Sequence[Unit]
) -> str | None:
    if status == 0 or verified(found).missing:
        return None
    return (
        f"::error::{language} --verify failed without naming a missing unit"
        f" (status {status})"
    )


def project_arguments(
    language: str, rust_checks: str, duplication_base: str | None
) -> FrozenList[str]:
    if language != "rust":
        return FrozenList((PYTHON_PROJECT,))
    base = (
        (f"--duplication-base={duplication_base}",)
        if duplication_base is not None
        else ()
    )
    return FrozenList((rust_checks, *base, RUST_PROJECT))


def runs_ignored_tests(language: str, rust_checks: str) -> bool:
    names = rust_checks.removeprefix(CHECKS).split(",")
    return language == "rust" and RELEASE_TESTS in names


def checks_command(standards: str, *arguments: str) -> FrozenList[str]:
    return FrozenList((
        "uv",
        "run",
        "--frozen",
        "-q",
        "--project",
        f"{standards}/checks",
        "python",
        "-I",
        "-m",
        "checks",
        *arguments,
    ))


def gate_command(
    standards: str, language: str, tier: Sequence[str], project: Sequence[str]
) -> FrozenList[str]:
    return checks_command(standards, "gate", language, *tier, *project)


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
