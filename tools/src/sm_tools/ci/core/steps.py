from typing import Final, final
lazy from collections.abc import Sequence

from std.collections import FrozenList
from std.record import record

USAGE: Final = """usage: ci-steps verify | part .|tools | checks [STANDARDS] | required [STANDARDS] [--nightly] | duplication [BASE] | summary | receipts | current
       ci-steps prune-caches FAMILY KEY

verify: query Librarian for the configured checks and write the missing count to GITHUB_OUTPUT.
part: run the checks of the named part.
checks: run the configured checks and verify their recorded passes.
required: run the base-sensitive guards and the checks that read installed replay data.
  With --nightly also run all Rust tests with the replay data, Rust and Python duplication,
  Python mutation checks, and count Python lines.
duplication: check for new Rust clones against BASE, default origin/main.
summary: say how to reproduce the run.
receipts: download main's newest unexpired runner receipts and name their folder in GITHUB_ENV.
current: write current=true to GITHUB_OUTPUT when GITHUB_SHA is still main's head.
prune-caches: delete the cache family's caches on main created before the cache KEY."""
RECEIPTS: Final = "runner-receipts"
MAIN: Final = "main"
VERIFY_ERROR: Final = (
    "::error::checks verify returned an incomplete or failed result"
)
TOOLS: Final = FrozenList(("uv", "run", "--locked", "--project", "tools"))
REQUIRED: Final = FrozenList((*TOOLS, "ci-steps", "required"))
GUARDS: Final = FrozenList((
    "copies",
    "literals",
    "game-boundary",
    "mechanisms",
))
REPLAY: Final = FrozenList((
    FrozenList(("baseline", "target/replay-receipt.toml")),
    FrozenList(("content",)),
    FrozenList(("faults",)),
))
PROOF_OVERRIDES: Final = FrozenList((
    "CARGO",
    "RUSTUP_TOOLCHAIN",
    "SM_REPLAY_BIN",
    "SM_REPLAY_CASE",
    "SM_RUN_RECEIPT",
    "SM_SEARCH_EXPECT_FAULT",
))
NIGHTLY_TESTS: Final = FrozenList((
    "cargo",
    "nextest",
    "run",
    "--locked",
    "--workspace",
    "--no-fail-fast",
    "--run-ignored",
    "all",
))


@final
@record
class Unit:
    record: str
    status: str
    language: str = ""
    check: str = ""
    errors: tuple[str, ...] | None = None


@final
@record
class Cache:
    id: int
    key: str
    created_at: str


@final
@record
class Artifact:
    id: int
    expired: bool
    branch: str | None


def missing_checks(found: Sequence[Unit | None], *, status: int) -> int | None:
    completed: set[str] = set()
    language = ""
    unproven = 0
    missing = 0
    for unit in found:
        match unit:
            case Unit(
                record="check", status="recorded" | "skipped" | "unproven"
            ):
                if (
                    not unit.check
                    or not unit.language
                    or unit.language in completed
                    or (language and language != unit.language)
                ):
                    return None
                language = unit.language
                unproven += int(unit.status == "unproven")
            case Unit(record="run", errors=()):
                expected = "failed" if unproven else "passed"
                if not language or unit.status != expected:
                    return None
                completed.add(language)
                missing += unproven
                language = ""
                unproven = 0
            case _:
                return None
    if (
        language
        or completed != {"python", "rust"}
        or status != int(missing > 0)
    ):
        return None
    return missing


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


def duplication_command(
    standards: str, pin: str, *, base: str | None, language: str
) -> FrozenList[str]:
    scope = (
        ("--baseline-from-ref", base, "--fail-on-new-clones=0", "--no-tips")
        if base is not None
        else ("--silent",)
    )
    return FrozenList((
        "npx",
        "-y",
        f"jscpd@{pin}",
        "--config",
        f"{standards}/jscpd.json",
        "--format",
        language,
        *scope,
        ".",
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
