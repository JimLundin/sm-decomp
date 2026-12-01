import tomllib
from dataclasses import dataclass
from typing import cast
lazy from collections.abc import Mapping
lazy from pathlib import Path

import pytest
from ordered import FrozenList, FrozenOrderedDict

from sm_tools.ci.shell import witnesses
from sm_tools.shell import engine_runner, process, run_context
lazy from sm_tools.core.engine_runner import BuildGroup

FIRST = "test::first"
SECOND = "test::second"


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
        if args[0] == "--list":
            listing = "\n".join(f"{name}: test" for name in case.listed)
            return process.Finished(
                0,
                f"{listing}\n\n{len(case.listed)} tests, 0 benchmarks\n".encode(),
                b"",
            )
        exit_code = case.libtest_status if args[0] == FIRST else 0
        verdict = "FAILED" if exit_code else "ok"
        summary = (
            f"test result: {verdict}. {int(exit_code == 0)} passed; "
            f"{int(exit_code != 0)} failed; 0 ignored; 0 measured; 0 filtered out;"
        )
        return process.Finished(
            exit_code,
            f"test {args[0]} ... {verdict}\nfixture contents\n{summary}\n".encode(),
            b"fixture contents",
        )

    def build(
        group: BuildGroup, _environment: Mapping[str, str]
    ) -> tuple[Path]:
        built.append(group)
        return (binary,)

    def metadata(_root: Path, _cargo: str) -> FrozenOrderedDict[Path, str]:
        return FrozenOrderedDict(((verify, "verify#1"),))

    def revision(*_args: str, cwd: Path) -> str:
        assert cwd == tmp_path
        return "revision"

    output = tmp_path / "receipt.toml"
    monkeypatch.setenv("SM_RUN_RECEIPT", str(output))
    monkeypatch.setattr(witnesses, "ROOT", tmp_path)
    monkeypatch.setattr(witnesses, "workspace_packages", metadata)
    monkeypatch.setattr(witnesses, "libtest", libtest)
    monkeypatch.setattr(engine_runner, "build", build)
    monkeypatch.setattr(run_context, "git_out", revision)
    assert witnesses.run((case.target,) if case.target else ()) == case.status
    assert len(built) == 1
    jobs = cast(
        "list[dict[str, object]]",
        tomllib.loads(output.read_text(encoding="utf-8"))["job"],
    )
    assert (
        jobs[0]["outcome"]
        == {0: "passed", 3: "incomplete", 4: "failed", 5: "failed"}[case.status]
    )
    (digest,) = cast("list[str]", jobs[0]["receipts"])
    detail = output.with_name("receipt.toml.details") / f"{digest}.toml"
    contents = detail.read_text(encoding="utf-8")
    rows = cast("list[dict[str, str]]", tomllib.loads(contents)["witness"])
    assert FrozenList(row["outcome"] for row in rows) == case.outcomes
    included = "--include-ignored" if case.target else "--ignored"
    assert tuple(commands[0]) == ("--list", included)
    names = (
        ()
        if case.status == 4
        else (case.target,)
        if case.target
        else (FIRST, SECOND)
    )
    assert sorted(tuple(args) for args in commands[1:]) == sorted(
        (name, "--exact", included, "--color", "never") for name in names
    )
    logs = capsys.readouterr()
    assert "fixture contents" not in contents + logs.out + logs.err
