from sys import executable
from typing import Final, final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.record import record
from std.result import Ok

from sm_tools.core.ci.witnesses import failures, verdict_without_output
from sm_tools.core.engine_runner import (
    FAILURE_WIDTH,
    CargoPackageId,
    failed_line,
)
from sm_tools.shell.application.engine_runner import Selection, run_selection
from sm_tools.shell.interfaces.ci.witnesses import Witnesses, exit_status
from tests.receipts import saved_receipt, witness_detail
from tests.test_engine_runner import artifact, cargo_calls, fake_cargo

FIRST: Final = "test::first"
SECOND: Final = "replay::played::tests::every_any_power_on_cut_resumes"
STATUS_OUTCOMES: Final = FrozenOrderedDict[int, str]((
    (0, "passed"),
    (3, "incomplete"),
    (4, "failed"),
    (5, "failed"),
))


@final
@record
class Case:
    target: str
    listed: FrozenList[str]
    libtest_status: int
    status: int
    outcomes: FrozenList[str]


def libtest(root: Path, *, verify: Path, case: Case) -> Path:
    binary = root / "verify"
    commands = root / "libtest-commands.log"
    names = "\n".join(f"{name}: test" for name in case.listed)
    listing = f"{names}\n\n{len(case.listed)} tests, 0 benchmarks\n"
    code = rf"""#!{executable}
from os import environ, getcwd
from pathlib import Path
from sys import argv, exit, stderr, stdout

assert getcwd() == {str(verify)!r}
assert environ.get("SM_WITNESS_TEST") == "selected"
_, first, *arguments = argv
with Path({str(commands)!r}).open("a") as log:
    _ = log.write(" ".join((first, *arguments)) + "\n")
if first == "--list":
    _ = stdout.write({listing!r})
    exit(0)
status = {case.libtest_status} if first == {FIRST!r} else 0
verdict = "FAILED" if status else "ok"
_ = stdout.write(
    f"test {{first}} ... {{verdict}}\nfixture contents\n"
    f"test result: {{verdict}}. {{int(status == 0)}} passed; "
    f"{{int(status != 0)}} failed; 0 ignored; 0 measured; 0 filtered out;"
)
_ = stderr.write("fixture contents")
exit(status)
"""
    _ = binary.write_text(code, encoding="utf-8")
    binary.chmod(0o755)
    return binary


def assert_ran_the_selected_tests(
    case: Case,
    commands: OrderedSequence[FrozenList[str]],
) -> None:
    included = "--include-ignored" if case.target else "--ignored"
    listing, *runs = commands
    assert listing == ("--list", included)
    names = (
        ()
        if case.status == 4
        else (case.target,)
        if case.target
        else (FIRST, SECOND)
    )
    assert sorted(runs) == sorted(
        (name, "--exact", included, "--color", "never") for name in names
    )


@pytest.mark.parametrize(
    "case",
    FrozenList((
        Case(
            target="",
            listed=FrozenList((FIRST, SECOND)),
            libtest_status=0,
            status=0,
            outcomes=FrozenList(("passed", "passed")),
        ),
        Case(
            target=FIRST,
            listed=FrozenList((FIRST,)),
            libtest_status=0,
            status=0,
            outcomes=FrozenList(("passed",)),
        ),
        Case(
            target="",
            listed=FrozenList((FIRST,)),
            libtest_status=0,
            status=4,
            outcomes=FrozenList(("incomplete", "failed")),
        ),
        Case(
            target="",
            listed=FrozenList((FIRST, SECOND)),
            libtest_status=101,
            status=5,
            outcomes=FrozenList(("failed", "passed")),
        ),
        Case(
            target="",
            listed=FrozenList((FIRST, SECOND)),
            libtest_status=99,
            status=3,
            outcomes=FrozenList(("incomplete", "passed")),
        ),
    )),
)
def test_witness_selection_retains_completed_results_and_redacts_output(
    tmp_path: Path,
    capsys: pytest.CaptureFixture[str],
    case: Case,
) -> None:
    receipt = witness_run(tmp_path, case=case)
    [job] = saved_receipt(receipt).job
    assert job.outcome == STATUS_OUTCOMES.get(case.status)
    [digest] = job.receipts
    detail = receipt.with_name("receipt.toml.details") / f"{digest}.toml"
    contents = detail.read_text(encoding="utf-8")
    assert (
        FrozenList(
            row.get("outcome") for row in witness_detail(detail).get("witness")
        )
        == case.outcomes
    )
    commands = (tmp_path / "libtest-commands.log").read_text(encoding="utf-8")
    assert_ran_the_selected_tests(
        case,
        FrozenList(FrozenList(line.split()) for line in commands.splitlines()),
    )
    logs = capsys.readouterr()
    assert "fixture contents" not in contents + logs.out + logs.err
    expected = int(case.status != 4 and not case.target)
    assert logs.err.count(f"TIMING witness {SECOND} seconds=") == expected
    assert f"TIMING witness {FIRST}" not in logs.err


def witness_run(tmp_path: Path, *, case: Case) -> Path:
    verify = tmp_path / "crates/verify"
    verify.mkdir(parents=True)
    _ = (verify / "required-witnesses.toml").write_text(
        f'group = ["{FIRST}", "{SECOND}"]\n', encoding="utf-8"
    )
    binary = libtest(tmp_path, verify=verify, case=case)
    cargo = fake_cargo(
        tmp_path / "cargo-bin",
        stdout=artifact("verify#1", "verify", binary, kind="lib"),
    )
    environment = FrozenOrderedDict.of({
        "CARGO": str(cargo),
        "SM_WITNESS_TEST": "selected",
    })
    missing = tmp_path / "missing"
    witnesses = Witnesses(
        target=case.target,
        log=print,
        environment=environment,
        on_missing=missing.touch,
    )
    selection = Selection(
        revision="revision",
        name="witnesses",
        inputs=FrozenOrderedDict[str, str](),
        jobs=FrozenList((witnesses.job(tmp_path, CargoPackageId("verify#1")),)),
    )
    output = tmp_path / "receipt.toml"
    receipt = run_selection(
        selection, output=output, log=print, environment=environment
    )
    assert exit_status(receipt, missing_test=missing.is_file()) == case.status
    assert len(cargo_calls(cargo)) == 1
    return output


LIBTEST_FAILURE: Final = f"""
running 1 test
test {FIRST} ... FAILED

failures:

---- {FIRST} stdout ----
fixture contents

thread '{FIRST}' (2720) panicked at crates/verify/src/replay/first.rs:2:31:
assertion `left == right` failed: fixture contents
  left: 2
 right: 3

failures:
    {FIRST}

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
"""


def test_a_failed_witness_names_its_panic_site_but_not_its_output() -> None:
    found = verdict_without_output(FIRST, 101, stdout=LIBTEST_FAILURE)
    assert isinstance(found, Ok)
    done = found.value
    named = f"TEST FAILURE {FIRST} at crates/verify/src/replay/first.rs:2:31"
    assert not done.passed
    first, *_ = done.lines
    assert first == named
    assert failures(FrozenList(("witness log", *done.lines))) == (named,)
    assert "fixture contents" not in "\n".join(done.lines)


def test_the_failed_line_is_bounded() -> None:
    long = "x" * (FAILURE_WIDTH + 100)
    line = failed_line(FrozenList((long, *(f"f{n}" for n in range(6)))))
    assert line == (
        f"Failed 7: {long[: FAILURE_WIDTH - 3]}...; f0; f1; f2; f3; 2 more"
    )
    assert failed_line(FrozenList(("only",))) == "Failed 1: only"
