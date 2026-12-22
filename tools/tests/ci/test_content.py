from os import environ, pathsep
from sys import executable
lazy from pathlib import Path

import pytest
from checks.runtime.process import run
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.replay_data import INSTALLED, PINS, stamp
from sm_tools.shell.application.engine_runner import Selection, run_selection
from sm_tools.shell.interfaces.ci import content


def fake_cargo(folder: Path, status: int) -> Path:
    folder.mkdir()
    cargo = folder / "cargo"
    _ = cargo.write_text(
        f"""#!/bin/sh
printf "%s\\n" "$PWD" "$SM_ROM" "$SM_CACHE" "$@" > "$0.log"
exit {status}
""",
        encoding="utf-8",
    )
    cargo.chmod(0o755)
    return cargo


def ignore_log(_message: str) -> None:
    pass


@pytest.mark.parametrize("status", FrozenList((0, 100)))
def test_content_records_the_locked_nextest_selection(
    tmp_path: Path,
    status: int,
) -> None:
    cargo = fake_cargo(tmp_path / "bin", status)
    rom = str(tmp_path / "installed/sm.smc")
    cache = str(tmp_path / "installed/cache")
    fixtures = FrozenOrderedDict[str, str]((
        ("PATH", f"{cargo.parent}{pathsep}"),
        ("SM_ROM", rom),
        ("SM_CACHE", cache),
    ))
    output = tmp_path / "receipt.toml"
    selection = Selection(
        revision="revision",
        name="content",
        inputs=FrozenOrderedDict[str, str](),
        jobs=FrozenList((content.content_job(tmp_path, fixtures),)),
    )
    receipt = run_selection(
        selection,
        output=output,
        log=ignore_log,
        environment=fixtures,
    )
    logged = cargo.with_name("cargo.log").read_text(encoding="utf-8")
    assert logged.splitlines() == [
        str(tmp_path),
        rom,
        cache,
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
    ]
    assert receipt.passed is (status == 0)
    assert [job.outcome for job in receipt.jobs] == [
        "passed" if status == 0 else "failed"
    ]
    assert output.read_text(encoding="utf-8") == receipt.toml()


def test_content_fails_when_the_installed_rom_is_missing(
    tmp_path: Path,
) -> None:
    install = tmp_path / "install"
    install.mkdir()
    _ = (install / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    variables = FrozenOrderedDict.of({
        "SM_CACHE": str(install / "cache"),
        "SM_ROM": str(install / "sm.smc"),
    })
    command = (
        executable,
        "-c",
        "from sm_tools.shell.interfaces.ci.content import run; raise SystemExit(run(()))",
    )
    done = run(
        *command,
        cwd=str(tmp_path),
        env=FrozenOrderedDict.of({**environ, **variables}),
    )
    assert done.returncode == 3
