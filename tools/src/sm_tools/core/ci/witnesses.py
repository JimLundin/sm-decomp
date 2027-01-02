import re
from re import MULTILINE
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record
from std.result import Err, Ok
lazy from std.collections import OrderedSequence, OrderedSet

DESCRIPTION: Final = (
    "Run the required ignored witnesses or one exact verification library test."
)
TEST_HELP: Final = "exact verify library test name"
NAME_ERROR: Final = "expected a fully qualified verify library test name"
NAME: Final = re.compile(r"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+")
SUMMARY: Final = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; \d+ filtered out;.*$",
    MULTILINE,
)
LIST_SUMMARY: Final = re.compile(r"^(\d+) tests?, \d+ benchmarks?$", MULTILINE)
LISTED: Final = ": test"
PANIC: Final = re.compile(r"^thread .* panicked at (\S+:\d+:\d+):$", MULTILINE)
FAILURES: Final = FrozenList(
    "TEST FAILURE ",
    "MISSING TEST ",
    "MISSING REQUIRED WITNESS ",
    "INFRASTRUCTURE FAILURE",
)


@final
@record
class Verdict:
    status: int
    summary: str
    counts: FrozenList[str]
    label: str


VERDICTS: Final = FrozenList(
    Verdict(
        status=0,
        summary="ok",
        counts=FrozenList("1", "0", "0", "0"),
        label="PASS",
    ),
    Verdict(
        status=101,
        summary="FAILED",
        counts=FrozenList("0", "1", "0", "0"),
        label="TEST FAILURE",
    ),
)


@final
@record
class Completion:
    passed: bool
    lines: FrozenList[str]


def required(names: OrderedSequence[str]) -> Ok[FrozenList[str]] | Err[str]:
    if len(names) != len(FrozenOrderedSet.of(names)):
        return Err("duplicate required witness")
    return Ok(FrozenList.of(names))


def inclusion(*, selected: bool) -> str:
    return "--include-ignored" if selected else "--ignored"


def discovery_failure(status: int) -> str:
    return f"libtest discovery failed (exit {status})"


def available(listing: str) -> Ok[FrozenOrderedSet[str]] | Err[str]:
    tests = FrozenOrderedSet.of(
        line.removesuffix(LISTED)
        for line in listing.splitlines()
        if line.endswith(LISTED)
    )
    if FrozenList.of(LIST_SUMMARY.findall(listing)) != FrozenList(
        str(len(tests))
    ):
        return Err("libtest did not report a complete test list")
    return Ok(tests)


def missing(
    names: OrderedSequence[str],
    tests: OrderedSet[str],
    *,
    selected: bool,
) -> OrderedSequence[str]:
    label = "MISSING TEST" if selected else "MISSING REQUIRED WITNESS"
    return FrozenList.of(
        f"{label} {name}" for name in names if name not in tests
    )


def single_test(name: str, included: str) -> FrozenList[str]:
    return FrozenList(name, "--exact", included, "--color", "never")


def panic_site(status: int, *, stdout: str) -> str:
    found = PANIC.search(stdout) if status else None
    return f" at {found.group(1)}" if found else ""


def completion(
    verdict: Verdict,
    *,
    name: str,
    status: int,
    stdout: str,
) -> Completion:
    reproduce = FrozenList(
        f"Reproduce with uv run --locked --project tools run witnesses {name}"
    )
    return Completion(
        passed=status == 0,
        lines=FrozenList(
            f"{verdict.label} {name}{panic_site(status, stdout=stdout)}",
            *(reproduce if status else ()),
        ),
    )


def verdict_without_output(
    name: str,
    status: int,
    *,
    stdout: str,
) -> Ok[Completion] | Err[str]:
    summary = SUMMARY.findall(stdout)
    for verdict in VERDICTS:
        if (
            status == verdict.status
            and FrozenList.of(summary)
            == FrozenList((verdict.summary, *verdict.counts))
            and f"test {name} ... {verdict.summary}" in stdout.splitlines()
        ):
            return Ok(
                completion(verdict, name=name, status=status, stdout=stdout)
            )
    return Err(
        f"{name}: libtest did not complete the required test (exit {status})"
    )


def passed(results: OrderedSequence[bool], *, selected: bool) -> str:
    label = "Selected tests" if selected else "Required witnesses"
    return f"{label} passed: {sum(results)}/{len(results)}"


def failures(log: OrderedSequence[str]) -> OrderedSequence[str]:
    return FrozenList.of(
        line
        for line in log
        if any(line.startswith(label) for label in FAILURES)
    )
