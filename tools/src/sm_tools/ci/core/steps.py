from dataclasses import replace
from functools import reduce
from typing import Final, final
lazy from collections.abc import Iterable

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedSequence, ReadableSequence

USAGE: Final = """usage: ci-steps verify | part .|tools|dashboard | checks [STANDARDS] [--isolated [--source-only]] | required [STANDARDS] [--nightly] | duplication [BASE] | summary | receipts | current
       ci-steps prune-caches FAMILY KEY

verify: query Librarian for the configured checks and write the missing count to GITHUB_OUTPUT.
part: run the checks of the named part.
checks: run the configured checks and verify their recorded passes.
  With --isolated --source-only, run without the private Rust test inputs.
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
    errors: FrozenList[str] | None = None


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


LANGUAGES: Final = FrozenOrderedSet(("python", "rust", "typescript"))


@final
@record
class Verification:
    completed: FrozenOrderedSet[str] = FrozenOrderedSet()
    language: str = ""
    unproven: int = 0
    missing: int = 0


def checked_unit(state: Verification, unit: Unit) -> Verification | None:
    if (
        not unit.check
        or unit.language not in LANGUAGES
        or unit.language in state.completed
        or (state.language and state.language != unit.language)
    ):
        return None
    return replace(
        state,
        language=unit.language,
        unproven=state.unproven + int(unit.status == "unproven"),
    )


def checked_run(state: Verification, unit: Unit) -> Verification | None:
    expected = "failed" if state.unproven else "passed"
    if not state.language or unit.status != expected:
        return None
    return Verification(
        completed=state.completed | FrozenOrderedSet((state.language,)),
        missing=state.missing + state.unproven,
    )


def checked(
    state: Verification | None, unit: Unit | None
) -> Verification | None:
    if state is None:
        return None
    match unit:
        case Unit(record="check", status="recorded" | "skipped" | "unproven"):
            return checked_unit(state, unit)
        case Unit(record="run", errors=()):
            return checked_run(state, unit)
        case _:
            return None


def missing_checks(
    found: ReadableSequence[Unit | None], *, status: int
) -> int | None:
    state = reduce(checked, found, Verification())
    if (
        state is None
        or state.language
        or len(state.completed) != len(LANGUAGES)
        or status != int(state.missing > 0)
    ):
        return None
    return state.missing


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


def stale_caches(
    caches: ReadableSequence[Cache], key: str
) -> OrderedSequence[int]:
    saved = next(
        (cache.created_at for cache in caches if cache.key == key), None
    )
    if saved is None:
        return FrozenList()
    return FrozenList(cache.id for cache in caches if cache.created_at < saved)


def from_main(artifact: Artifact) -> bool:
    return not artifact.expired and artifact.branch == MAIN


def latest_receipts(artifacts: Iterable[Artifact]) -> int | None:
    return next((found.id for found in artifacts if from_main(found)), None)


def reproduce(sha: str, run_id: str) -> str:
    return f"Reproduce {sha} with gh run rerun {run_id} --failed"
