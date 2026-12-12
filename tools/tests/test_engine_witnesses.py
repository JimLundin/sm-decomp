from queue import SimpleQueue
from typing import Final, final
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict
from std.record import record
lazy from checks.runtime.process import ProcessResult

from sm_tools.ci.core.witnesses import failures, verdict_without_output
from sm_tools.ci.shell import witnesses
from sm_tools.core.engine_runner import FAILURE_WIDTH, failed_line
from sm_tools.shell import engine_runner, process, run_context
from tests.receipts import saved_receipt, witness_detail
lazy from sm_tools.core.engine_runner import BuildGroup

FIRST: Final = "test::first"
SECOND: Final = "test::second"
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


@final
class Fakes:
    def __init__(self, root: Path, case: Case) -> None:
        self._root = root
        self._case = case
        self._commands = SimpleQueue[FrozenList[str]]()
        self._built = FrozenList[BuildGroup]()

    @property
    def verify(self) -> Path:
        return self._root / "crates/verify"

    @property
    def binary(self) -> Path:
        return self._root / "verify"

    def drained_commands(self) -> FrozenList[FrozenList[str]]:
        queued = self._commands
        return FrozenList(queued.get_nowait() for _ in range(queued.qsize()))

    @property
    def built(self) -> FrozenList[BuildGroup]:
        return self._built

    def libtest(
        self,
        _binary: Path,
        _cwd: Path,
        _environment: Mapping[str, str],
        *args: str,
    ) -> process.Finished:
        self._commands.put(FrozenList(args))
        first, *_ = args
        if first == "--list":
            listing = "\n".join(f"{name}: test" for name in self._case.listed)
            count = len(self._case.listed)
            return process.Finished(
                0, f"{listing}\n\n{count} tests, 0 benchmarks\n".encode(), b""
            )
        exit_code = self._case.libtest_status if first == FIRST else 0
        verdict = "FAILED" if exit_code else "ok"
        summary = (
            f"test result: {verdict}. {int(exit_code == 0)} passed; "
            f"{int(exit_code != 0)} failed; 0 ignored; 0 measured; 0 filtered out;"
        )
        return process.Finished(
            exit_code,
            f"test {first} ... {verdict}\nfixture contents\n{summary}\n".encode(),
            b"fixture contents",
        )

    def build(
        self, group: BuildGroup, _environment: Mapping[str, str]
    ) -> tuple[Path]:
        self._built = FrozenList((*self._built, group))
        return (self.binary,)

    def metadata(
        self, _root: Path, _cargo: str
    ) -> FrozenOrderedDict[Path, str]:
        return FrozenOrderedDict(((self.verify, "verify#1"),))

    def revision(self, directory: str, *_arguments: str) -> ProcessResult:
        assert directory == str(self._root)
        return run("echo", "revision")


def fakes(root: Path, case: Case) -> Fakes:
    made = Fakes(root, case)
    made.verify.mkdir(parents=True)
    _ = (made.verify / "required-witnesses.toml").write_text(
        f'group = ["{FIRST}", "{SECOND}"]\n', encoding="utf-8"
    )
    made.binary.touch()
    return made


def assert_ran_the_selected_tests(
    case: Case, commands: Sequence[FrozenList[str]]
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
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: Case,
) -> None:
    fake = fakes(tmp_path, case)
    output = tmp_path / "receipt.toml"
    monkeypatch.setenv("SM_RUN_RECEIPT", str(output))
    monkeypatch.setattr(witnesses, "ROOT", tmp_path)
    monkeypatch.setattr(witnesses, "workspace_packages", fake.metadata)
    monkeypatch.setattr(witnesses, "libtest", fake.libtest)
    monkeypatch.setattr(engine_runner, "build", fake.build)
    monkeypatch.setattr(run_context, "git", fake.revision)
    assert witnesses.run((case.target,) if case.target else ()) == case.status
    assert len(fake.built) == 1
    (job,) = saved_receipt(output).job
    assert job.outcome == STATUS_OUTCOMES.get(case.status)
    (digest,) = job.receipts
    detail = output.with_name("receipt.toml.details") / f"{digest}.toml"
    contents = detail.read_text(encoding="utf-8")
    assert (
        FrozenList(row.outcome for row in witness_detail(detail).witness)
        == case.outcomes
    )
    assert_ran_the_selected_tests(case, fake.drained_commands())
    logs = capsys.readouterr()
    assert "fixture contents" not in contents + logs.out + logs.err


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
    done = verdict_without_output(FIRST, 101, LIBTEST_FAILURE)
    named = f"TEST FAILURE {FIRST} at crates/verify/src/replay/first.rs:2:31"
    assert not done.passed
    first, *_ = done.lines
    assert first == named
    assert failures(("witness log", *done.lines)) == (named,)
    assert "fixture contents" not in "\n".join(done.lines)


def test_the_failed_line_is_bounded() -> None:
    long = "x" * (FAILURE_WIDTH + 100)
    line = failed_line(FrozenList((long, *(f"f{n}" for n in range(6)))))
    assert line == (
        f"Failed 7: {long[: FAILURE_WIDTH - 3]}...; f0; f1; f2; f3; 2 more"
    )
    assert failed_line(("only",)) == "Failed 1: only"
