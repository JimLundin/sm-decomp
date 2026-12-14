lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.replay_data import INSTALLED, PINS, stamp
from sm_tools.ci.shell import content
from sm_tools.shell import process
from sm_tools.shell.engine_runner import Selection, run_selection
from sm_tools.shell.process import CompletedProcess


@pytest.mark.parametrize("status", [0, 100])
def test_content_records_the_locked_nextest_selection(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, status: int
) -> None:
    fixtures: FrozenOrderedDict[str, str] = FrozenOrderedDict((
        ("SM_ROM", str(tmp_path / "installed/sm.smc")),
        ("SM_CACHE", str(tmp_path / "installed/cache")),
    ))
    calls: list[Sequence[str]] = []

    def nextest(
        *command: str, cwd: str, env: Mapping[str, str], capture_stderr: bool
    ) -> CompletedProcess[bytes]:
        assert cwd == str(tmp_path)
        assert env == fixtures
        assert not capture_stderr
        calls.append(command)
        return CompletedProcess(command, status, b"")

    monkeypatch.setattr(process, "output", nextest)
    output = tmp_path / "receipt.toml"
    receipt = run_selection(
        Selection(
            "revision",
            "content",
            FrozenOrderedDict(),
            FrozenList((content.content_job(tmp_path, fixtures),)),
        ),
        output,
        lambda _: None,
        environment=fixtures,
    )
    assert [tuple(command) for command in calls] == [
        (
            "cargo",
            "nextest",
            "run",
            "--locked",
            "--no-fail-fast",
            "--run-ignored",
            "all",
            "--hide-progress-bar",
            "--failure-output",
            "never",
            "--success-output",
            "never",
            "-p",
            "data",
            "-p",
            "import",
        )
    ]
    assert receipt.passed is (status == 0)
    assert [job.outcome for job in receipt.jobs] == [
        "passed" if status == 0 else "failed"
    ]
    assert output.read_text(encoding="utf-8") == receipt.toml()


def test_content_fails_when_the_installed_rom_is_missing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    install = tmp_path / "install"
    install.mkdir()
    _ = (install / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    monkeypatch.setattr(content, "ROOT", tmp_path)
    monkeypatch.setenv("SM_CACHE", str(install / "cache"))
    monkeypatch.setenv("SM_ROM", str(install / "sm.smc"))
    missing_fixture = 3
    assert content.run(()) == missing_fixture
