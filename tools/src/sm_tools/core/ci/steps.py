from functools import reduce
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedSet
from std.record import amend, record, to
lazy from std.collections import OrderedSequence

from sm_tools.core.ci.replay_selection import PLAYED_TEST

USAGE: Final = """usage: ci-steps verify | plan | build-tests | named-cases | rust-audit | part .|tools|dashboard | checks [STANDARDS] [--isolated [--source-only]] | required [STANDARDS] [--nightly] | duplication [BASE] | summary | current | proven
       ci-steps prune-caches FAMILY KEY
       ci-steps rust-compare BASE REPORT

verify: write the missing count and whether Rust tests need a build to GITHUB_OUTPUT.
plan: write whether to run checks and build Rust tests to GITHUB_OUTPUT.
build-tests: compile the workspace test binaries before Standards runs the tests.
named-cases: check Rust storage, parameters and serialization with the Standards compiler.
rust-audit: run all Rust source rules on committed HEAD in isolation and write JSON Lines.
rust-compare: compare BASE to committed HEAD under the current Rust rules. Write the full Markdown report to REPORT and the summary to stdout.
part: run the checks of the named part.
checks: run the configured checks and verify their recorded passes.
  With --isolated --source-only, run without the private Rust test inputs.
required: run the base-sensitive guards and the checks that read installed replay data.
  With --nightly also run the reviewed played runs, the remaining Rust tests with the replay
  data, Rust and Python duplication, Python mutation checks, and count Python lines.
duplication: check for new Rust clones against BASE, default origin/main.
summary: say how to reproduce the run.
current: write current=true to GITHUB_OUTPUT when GITHUB_SHA is still main's head.
proven: write passed=true for trusted PR checks and replay on GITHUB_SHA against PUSH_BASE.
prune-caches: delete the cache family's caches on main created before the cache KEY."""
VERIFY_ERROR: Final = (
    "::error::checks verify returned an incomplete or failed result"
)
TOOLS: Final = FrozenList("uv", "run", "--locked", "--project", "tools")
REQUIRED: Final = FrozenList(*TOOLS, "ci-steps", "required")
GUARDS: Final = FrozenList(
    "copies",
    "literals",
    "game-boundary",
    "mechanisms",
)
REPLAY: Final = FrozenList(
    FrozenList("baseline", "target/replay-receipt.toml"),
    FrozenList("content"),
    FrozenList("faults"),
)
PROOF_OVERRIDES: Final = FrozenList(
    "CARGO",
    "RUSTUP_TOOLCHAIN",
    "SM_REPLAY_BIN",
    "SM_REPLAY_CASE",
    "SM_PLAYED",
    "SM_PLAYED_RECEIPT",
    "SM_RUN_RECEIPT",
    "SM_SEARCH_EXPECT_FAULT",
)
NIGHTLY_TESTS: Final = FrozenList(
    "cargo",
    "nextest",
    "run",
    "--locked",
    "--workspace",
    "--no-fail-fast",
    "--run-ignored",
    "all",
    "-E",
    f"not (package(verify) & test(={PLAYED_TEST}))",
)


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


LANGUAGES: Final = FrozenOrderedSet("python", "rust", "typescript")


@final
@record
class Verification:
    completed: FrozenOrderedSet[str] = FrozenOrderedSet()
    language: str = ""
    unproven: int = 0
    missing: int = 0
    rust_tests: bool = False


def checked_unit(state: Verification, unit: Unit) -> Verification | None:
    if (
        not unit.check
        or unit.language not in LANGUAGES
        or unit.language in state.completed
        or (state.language and state.language != unit.language)
    ):
        return None
    return amend(
        state,
        to(
            Verification,
            language=unit.language,
            unproven=state.unproven + int(unit.status == "unproven"),
            rust_tests=state.rust_tests
            or (
                unit.language == "rust"
                and unit.check == "test"
                and unit.status == "unproven"
            ),
        ),
    )


def checked_run(state: Verification, unit: Unit) -> Verification | None:
    expected = "failed" if state.unproven else "passed"
    if not state.language or unit.status != expected:
        return None
    return Verification(
        completed=state.completed | FrozenOrderedSet(state.language),
        missing=state.missing + state.unproven,
        rust_tests=state.rust_tests,
    )


def checked(
    state: Verification | None,
    unit: Unit | None,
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


def verification(
    found: OrderedSequence[Unit | None],
    *,
    status: int,
) -> Verification | None:
    state = reduce(checked, found, Verification())
    if (
        state is None
        or state.language
        or len(state.completed) != len(LANGUAGES)
        or status != int(state.missing > 0)
    ):
        return None
    return state


def checks_command(standards: str, *arguments: str) -> FrozenList[str]:
    return FrozenList(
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
    )


def duplication_command(
    standards: str,
    pin: str,
    *,
    base: str | None,
    language: str,
) -> FrozenList[str]:
    scope = (
        ("--baseline-from-ref", base, "--fail-on-new-clones=0", "--no-tips")
        if base is not None
        else ("--silent",)
    )
    return FrozenList(
        "npx",
        "-y",
        f"jscpd@{pin}",
        "--config",
        f"{standards}/checks/src/checks/jscpd.json",
        "--format",
        language,
        *scope,
        ".",
    )


def stale_caches(
    caches: OrderedSequence[Cache],
    key: str,
) -> OrderedSequence[int]:
    saved = next(
        (cache.created_at for cache in caches if cache.key == key), None
    )
    if saved is None:
        return FrozenList()
    return FrozenList.of(
        cache.id for cache in caches if cache.created_at < saved
    )


def reproduce(sha: str, run_id: str) -> str:
    return (
        f"Confirm the head and base still match the run for {sha}. "
        f"Retry all jobs together with gh run rerun {run_id}."
    )
