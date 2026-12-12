lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.replay_data import INSTALLED, PINS, stamp
from sm_tools.ci.shell import content
from sm_tools.shell import process
from sm_tools.shell.engine_runner import Selection, run_selection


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
        command: Sequence[str],
        *,
        cwd: Path,
        environment: Mapping[str, str],
        capture_stderr: bool,
    ) -> process.Finished:
        assert cwd == tmp_path
        assert environment == fixtures
        assert not capture_stderr
        calls.append(command)
        return process.Finished(status=status, stdout=b"", stderr=b"")

    monkeypatch.setattr(process, "run", nextest)
    output = tmp_path / "receipt.toml"
    receipt = run_selection(
        Selection(
            revision="revision",
            name="content",
            inputs=FrozenOrderedDict(),
            jobs=FrozenList((
                content.content_job(tmp_path, environment=fixtures),
            )),
        ),
        output=output,
        log=lambda _: None,
        environment=fixtures,
    )
    assert [tuple(command) for command in calls] == [
        (
            "cargo",
            "nextest",
            "run",
            "--locked",
            "--no-fail-fast",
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
