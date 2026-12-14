import re
from typing import Final, final
lazy from collections.abc import Sequence

from std.collections import FrozenList, FrozenOrderedSet
from std.record import record

DESCRIPTION: Final = (
    "Run the required ignored witnesses or one exact verification library test."
)
TEST_HELP: Final = "exact verify library test name"
NAME_ERROR: Final = "expected a fully qualified verify library test name"
NAME: Final = re.compile(r"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+")
SUMMARY: Final = re.compile(
    r"^test result: (ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; \d+ filtered out;.*$",
    re.MULTILINE,
)
LIST_SUMMARY: Final = re.compile(
    r"^(\d+) tests?, \d+ benchmarks?$", re.MULTILINE
)
LISTED: Final = ": test"
PANIC: Final = re.compile(
    r"^thread .* panicked at (\S+:\d+:\d+):$", re.MULTILINE
)
FAILURES: Final = FrozenList((
    "TEST FAILURE ",
    "MISSING TEST ",
    "MISSING REQUIRED WITNESS ",
    "INFRASTRUCTURE FAILURE",
))


@final
@record
class Verdict:
    status: int
    summary: str
    counts: FrozenList[str]
    label: str


VERDICTS: Final = FrozenList((
    Verdict(
        status=0,
        summary="ok",
        counts=FrozenList(("1", "0", "0", "0")),
        label="PASS",
    ),
    Verdict(
        status=101,
        summary="FAILED",
        counts=FrozenList(("0", "1", "0", "0")),
        label="TEST FAILURE",
    ),
))


@final
@record
class Completion:
    passed: bool
    lines: FrozenList[str]


def required(names: FrozenList[str]) -> FrozenList[str]:
    if len(names) != len(FrozenOrderedSet(names)):
        message = "duplicate required witness"
        raise ValueError(message)
    return names


def inclusion(*, selected: bool) -> str:
    return "--include-ignored" if selected else "--ignored"


def discovery_failure(status: int) -> str:
    return f"libtest discovery failed (exit {status})"


def available(listing: str) -> FrozenOrderedSet[str]:
    tests = FrozenOrderedSet(
        line.removesuffix(LISTED)
        for line in listing.splitlines()
        if line.endswith(LISTED)
    )
    if LIST_SUMMARY.findall(listing) != [str(len(tests))]:
        message = "libtest did not report a complete test list"
        raise ValueError(message)
    return tests


def missing(
    names: FrozenList[str], tests: FrozenOrderedSet[str], *, selected: bool
) -> FrozenList[str]:
    label = "MISSING TEST" if selected else "MISSING REQUIRED WITNESS"
    return FrozenList(f"{label} {name}" for name in names if name not in tests)


def single_test(name: str, included: str) -> FrozenList[str]:
    return FrozenList((name, "--exact", included, "--color", "never"))


def panic_site(status: int, stdout: str) -> str:
    found = PANIC.search(stdout) if status else None
    return f" at {found.group(1)}" if found else ""


def completion(
    verdict: Verdict, name: str, *, status: int, stdout: str
) -> Completion:
    reproduce = FrozenList((
        f"Reproduce with uv run --locked --project tools run witnesses {name}",
    ))
    return Completion(
        passed=status == 0,
        lines=FrozenList((
            f"{verdict.label} {name}{panic_site(status, stdout)}",
            *(reproduce if status else ()),
        )),
    )


def verdict_without_output(
    name: str, status: int, *, stdout: str
) -> Completion:
    summary = SUMMARY.findall(stdout)
    for verdict in VERDICTS:
        if (
            status == verdict.status
            and summary == [(verdict.summary, *verdict.counts)]
            and f"test {name} ... {verdict.summary}" in stdout.splitlines()
        ):
            return completion(verdict, name, status=status, stdout=stdout)
    message = (
        f"{name}: libtest did not complete the required test (exit {status})"
    )
    raise ValueError(message)


def passed(results: FrozenList[bool], *, selected: bool) -> str:
    label = "Selected tests" if selected else "Required witnesses"
    return f"{label} passed: {sum(results)}/{len(results)}"


def failures(log: Sequence[str]) -> FrozenList[str]:
    return FrozenList(
        line
        for line in log
        if any(line.startswith(label) for label in FAILURES)
    )
