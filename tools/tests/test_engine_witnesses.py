from dataclasses import dataclass
lazy from collections.abc import Mapping
lazy from pathlib import Path

import pytest
from checks.runtime.process import run as run_process
from ordered.types import FrozenList, FrozenOrderedDict
lazy from checks.runtime.process import ProcessResult

from sm_tools.ci.shell import witnesses
from sm_tools.shell import engine_runner, process, run_context
from tests.receipts import saved_receipt, witness_detail
lazy from sm_tools.core.engine_runner import BuildGroup

FIRST = "test::first"
SECOND = "test::second"
STATUS_OUTCOMES = FrozenOrderedDict[int, str]((
    (0, "passed"),
    (3, "incomplete"),
    (4, "failed"),
    (5, "failed"),
))


@dataclass(frozen=True)
class Case:
    target: str
    listed: FrozenList[str]
    libtest_status: int
    status: int
    outcomes: FrozenList[str]


@pytest.mark.parametrize(
    "case",
    [
        Case(
            "",
            FrozenList((FIRST, SECOND)),
            0,
            0,
            FrozenList(("passed", "passed")),
        ),
        Case(FIRST, FrozenList((FIRST,)), 0, 0, FrozenList(("passed",))),
        Case(
            "", FrozenList((FIRST,)), 0, 4, FrozenList(("incomplete", "failed"))
        ),
        Case(
            "",
            FrozenList((FIRST, SECOND)),
            101,
            5,
            FrozenList(("failed", "passed")),
        ),
        Case(
            "",
            FrozenList((FIRST, SECOND)),
            99,
            3,
            FrozenList(("incomplete", "passed")),
        ),
    ],
)
def test_witness_selection_retains_completed_results_and_redacts_output(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
    case: Case,
) -> None:
    verify = tmp_path / "crates/verify"
    verify.mkdir(parents=True)
    _ = (verify / "required-witnesses.toml").write_text(
        f'group = ["{FIRST}", "{SECOND}"]\n', encoding="utf-8"
    )
    binary = tmp_path / "verify"
    binary.touch()
    commands: list[FrozenList[str]] = []
    built: list[BuildGroup] = []

    def libtest(
        _binary: Path, _cwd: Path, _environment: Mapping[str, str], *args: str
    ) -> process.Finished:
        commands.append(FrozenList(args))
        first, *_ = args
        if first == "--list":
            listing = "\n".join(f"{name}: test" for name in case.listed)
            return process.Finished(
                0,
                f"{listing}\n\n{len(case.listed)} tests, 0 benchmarks\n".encode(),
                b"",
            )
        exit_code = case.libtest_status if first == FIRST else 0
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
        group: BuildGroup, _environment: Mapping[str, str]
    ) -> tuple[Path]:
        built.append(group)
        return (binary,)

    def metadata(_root: Path, _cargo: str) -> FrozenOrderedDict[Path, str]:
        return FrozenOrderedDict(((verify, "verify#1"),))

    def revision(directory: str, *_arguments: str) -> ProcessResult:
        assert directory == str(tmp_path)
        return run_process("echo", "revision")

    output = tmp_path / "receipt.toml"
    monkeypatch.setenv("SM_RUN_RECEIPT", str(output))
    monkeypatch.setattr(witnesses, "ROOT", tmp_path)
    monkeypatch.setattr(witnesses, "workspace_packages", metadata)
    monkeypatch.setattr(witnesses, "libtest", libtest)
    monkeypatch.setattr(engine_runner, "build", build)
    monkeypatch.setattr(run_context, "git", revision)
    assert witnesses.run((case.target,) if case.target else ()) == case.status
    assert len(built) == 1
    (job,) = saved_receipt(output).job
    assert job.outcome == STATUS_OUTCOMES.get(case.status)
    (digest,) = job.receipts
    detail = output.with_name("receipt.toml.details") / f"{digest}.toml"
    contents = detail.read_text(encoding="utf-8")
    assert (
        FrozenList(row.outcome for row in witness_detail(detail).witness)
        == case.outcomes
    )
    included = "--include-ignored" if case.target else "--ignored"
    listing, *runs = commands
    assert tuple(listing) == ("--list", included)
    names = (
        ()
        if case.status == 4
        else (case.target,)
        if case.target
        else (FIRST, SECOND)
    )
    assert sorted(tuple(args) for args in runs) == sorted(
        (name, "--exact", included, "--color", "never") for name in names
    )
    logs = capsys.readouterr()
    assert "fixture contents" not in contents + logs.out + logs.err
