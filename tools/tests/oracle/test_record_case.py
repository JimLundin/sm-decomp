from pathlib import Path
from sys import executable
from typing import Final

import pytest
from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence

from sm_tools.shell.application.process import output
from sm_tools.shell.interfaces.cli import oracle

CASE: Final = "movement/ceres-moonfall"
CONSOLE: Final = "from sm_tools.shell.interfaces.cli.oracle import main; raise SystemExit(main())"


def timed_failure(stderr: bytes) -> bytes:
    failure, measurement = stderr.splitlines()
    prefix = b"TIMING oracle record-case seconds="
    assert measurement.startswith(prefix)
    assert float(measurement.removeprefix(prefix)) >= 0
    return failure


def test_movie_option_reaches_the_archive_pin(tmp_path: Path) -> None:
    movie = tmp_path / "local movie.lsmv"
    movie.touch()
    result = output(
        executable,
        "-c",
        CONSOLE,
        "record-case",
        CASE,
        "--movie",
        movie.name,
        cwd=tmp_path,
        env=FrozenOrderedDict.of({"SM_REPLAY_DATA": str(tmp_path / "data")}),
    )
    assert result.returncode == 1
    assert (
        timed_failure(result.stderr)
        == b"record-case: movie archive pin differs"
    )


@pytest.mark.parametrize("flag", FrozenList(("--bundle", "--camera", "--pads")))
def test_movie_disallows_other_recording_options(
    flag: str,
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit) as failure:
        _ = oracle.dispatch(
            FrozenList(("record-case", CASE, "--movie", "movie", flag, "input"))
        )
    assert failure.value.code == 2
    assert "--movie cannot be combined" in capsys.readouterr().err


@pytest.mark.parametrize(
    "cases",
    FrozenList((
        FrozenList(("another/case",)),
        FrozenList((CASE, "another/case")),
        FrozenList((CASE, CASE)),
    )),
)
def test_movie_requires_only_the_moonfall_case(
    cases: OrderedSequence[str],
    capsys: pytest.CaptureFixture[str],
) -> None:
    with pytest.raises(SystemExit) as failure:
        _ = oracle.dispatch(
            FrozenList(("record-case", *cases, "--movie", "movie"))
        )
    assert failure.value.code == 2
    assert (
        f"--movie requires exactly one case, {CASE}" in capsys.readouterr().err
    )


def test_camera_and_bundle_can_be_used_together(tmp_path: Path) -> None:
    result = output(
        executable,
        "-c",
        CONSOLE,
        "record-case",
        "camera/unchanged-centre-follow",
        "--camera",
        "recipe",
        "--bundle",
        "bundle",
        cwd=tmp_path,
        env=FrozenOrderedDict.of({
            "SM_REPLAY_DATA": str(tmp_path / "missing/data")
        }),
    )
    assert result.returncode == 1
    assert (
        timed_failure(result.stderr)
        == b"record-case: Install replay data or set SM_REPLAY_DATA"
    )
