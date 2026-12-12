from hashlib import sha256
from os import pathsep
from sys import executable
from typing import Final
lazy from collections.abc import Callable, Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.replay_data import INSTALLED, PINS, stamp
from sm_tools.ci.core.replay_selection import shards
from sm_tools.ci.shell import (
    check_replay_transition,
    replay_selection,
    witnesses,
)
from sm_tools.ci.shell.replay_selection import run_baseline, run_case
from sm_tools.shell import process
from sm_tools.shell.engine_runner import Job, JobResult
from tests.receipts import SavedResult, saved_receipt
lazy from sm_tools.core.engine_runner import BuildRequest

SEPARATOR: Final = "\x1f"
FAKE: Final = f"""#!{executable}
import json
import os
import sys
lazy from pathlib import Path

role = Path(sys.argv[0]).name
args = sys.argv[1:]
with open(os.environ["FAKE_LOG"], "a") as log:
    log.write({SEPARATOR!r}.join([role, *args]) + "\\n")


def status(name):
    return int(os.environ.get(name, "0"))


def after(flag):
    return args[args.index(flag) + 1]


if role == "cargo":
    package = "verify"
    if args[0] == "metadata":
        print(json.dumps({{"packages": [{{
            "manifest_path": str(Path.cwd() / "crates/verify/Cargo.toml"),
            "id": package,
        }}]}}))
    else:
        print(json.dumps({{
            "reason": "compiler-artifact",
            "package_id": package,
            "executable": os.environ["FAKE_EXECUTABLE"],
            "target": {{"name": "replay", "kind": ["bin"]}},
            "profile": {{"test": False}},
        }}))
    sys.exit(0)

if role == "required-witnesses":
    print("witness log")
    if status("WITNESS_STATUS"):
        print("TEST FAILURE test::first at crates/verify/src/replay/first.rs:3:5")
    sys.exit(status("WITNESS_STATUS"))
if args[0] == "list":
    print("\\n".join(f"case-{{n}}" for n in range(int(os.environ["FAKE_CASES"]))))
    sys.exit(status("LIST_STATUS"))
if args[0] == "check" and "--shard" in args:
    shard = after("--shard")
    Path(after("--write")).write_text(shard + "\\n")
    print(f"shard {{shard}} log")
    sys.exit(17 if shard == os.environ.get("FAILING_SHARD") else 0)
if args[0] in ("check", "run"):
    if "--write" in args:
        Path(after("--write")).write_text("observed\\n")
    sys.exit(status("REPLAY_STATUS"))
if args[0] == "merge":
    receipts = [Path(args[i + 1]).read_text() for i, arg in enumerate(args) if arg == "--receipt"]
    Path(after("--write")).write_text("".join(receipts))
    sys.exit(0)
sys.exit(87)
"""
TRANSITION_CALL: Final = "transition"
TRANSITION: Final = FrozenList((TRANSITION_CALL,))
INDEX: Final = "scenarios/replay/index.toml"
CHECK: Final = FrozenList(("replay", "check", INDEX))
MERGE: Final = FrozenList((
    "replay",
    "merge",
    INDEX,
    "--all",
    "--baseline",
    "scenarios/replay/baseline.toml",
))
CASE: Final = "blocks/missing-requests"


def after(words: Sequence[str], flag: str) -> str:
    match words[words.index(flag) + 1 :]:
        case (value, *_):
            return value
        case _:
            raise ValueError(flag)


def inputs(root: Path) -> FrozenList[str]:
    return FrozenList((
        "--baseline",
        "scenarios/replay/baseline.toml",
        "--cache",
        str(root / "recorded-cache"),
        "--rom",
        "player-rom",
        "--native",
        "recorded-native",
        "--bundle",
        "",
    ))


def package(_checkout: Path, _environment: Mapping[str, str]) -> str:
    return "verify"


def fake_witness(
    _checkout: Path,
    _package: str,
    _target: str,
    log: Callable[[str], None],
    *,
    environment: Mapping[str, str],
) -> Job:
    def execute(
        _artifacts: Mapping[BuildRequest, Path], _scratch: Path
    ) -> JobResult:
        result = process.run(("required-witnesses",), environment=environment)
        for line in (result.stdout + result.stderr).decode().splitlines():
            log(line)
        return JobResult("failed" if result.status else "passed")

    return Job("witnesses", FrozenList(), execute)


def installed_fakes(tmp_path: Path) -> Path:
    for role in ("replay", "required-witnesses", "cargo"):
        fake = tmp_path / role
        _ = fake.write_text(FAKE)
        fake.chmod(0o755)
    log = tmp_path / "calls"
    log.touch()
    _ = (tmp_path / INSTALLED).write_text(stamp(PINS), encoding="utf-8")
    return log


def fake_environment(tmp_path: Path, log: Path) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict({
        "SM_REPLAY_BIN": str(tmp_path / "replay"),
        "FAKE_LOG": str(log),
        "SM_CACHE": str(tmp_path / "recorded-cache"),
        "SM_ROM": "player-rom",
        "SM_AUDIO_NATIVE": "recorded-native",
        "FAKE_CASES": "77",
        "SM_RUN_RECEIPT": str(tmp_path / "run.toml"),
        "FAKE_EXECUTABLE": str(tmp_path / "replay"),
        "CARGO": str(tmp_path / "cargo"),
        "CARGO_TARGET_DIR": str(tmp_path / "build"),
    })


def logged_transition(log: Path, status: int) -> Callable[[Path], int]:
    def transition(_root: Path) -> int:
        with log.open("a", encoding="utf-8") as written:
            _ = written.write(f"{TRANSITION_CALL}\n")
        return status

    return transition


def fakes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    transition_status: int = 0,
    *,
    actual_build: bool = False,
) -> Path:
    log = installed_fakes(tmp_path)
    monkeypatch.setenv("PATH", str(tmp_path), prepend=pathsep)
    for name, value in fake_environment(tmp_path, log).items():
        monkeypatch.setenv(name, value)
    monkeypatch.delenv("SM_BUNDLE", raising=False)
    monkeypatch.setattr(
        check_replay_transition,
        "check",
        logged_transition(log, transition_status),
    )
    if actual_build:
        monkeypatch.delenv("SM_REPLAY_BIN")
    else:
        monkeypatch.setattr(replay_selection, "verify_package", package)
    monkeypatch.setattr(witnesses, "job", fake_witness)
    return log


def calls(log: Path) -> FrozenList[FrozenList[str]]:
    return FrozenList(
        FrozenList(line.split(SEPARATOR))
        for line in log.read_text(encoding="utf-8").splitlines()
    )


def test_checks_one_case_after_the_transition_claims(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch)
    assert run_case(CASE, FrozenList[str]()) == 0
    first, check = calls(log)
    assert first == TRANSITION
    assert check[:-1] == (*CHECK, "--case", CASE, *inputs(tmp_path), "--write")


def test_propagates_the_check_status(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _ = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("REPLAY_STATUS", "19")
    assert run_case(CASE, FrozenList[str]()) == 19


def test_stops_at_a_failed_transition_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch, transition_status=23)
    assert run_case(CASE, FrozenList[str]()) == 23
    assert calls(log) == (TRANSITION,)


def test_merges_every_shard_after_one_transition_check(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch)
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) == 0
    assert receipt.read_text() == "0/3\n1/3\n2/3\n"
    made = calls(log)
    first, *_ = made
    assert first == TRANSITION
    assert made.count(TRANSITION) == 1
    checks = FrozenList(call for call in made if call[:3] == CHECK[:3])
    shards = sorted(after(call, "--shard") for call in checks)
    assert shards == ["0/3", "1/3", "2/3"]
    arguments = inputs(tmp_path)
    for call in checks:
        assert call[: len(CHECK) + 1 + len(arguments)] == (
            *CHECK,
            "--all",
            *arguments,
        )
    (merge,) = FrozenList(call for call in made if call[:3] == MERGE[:3])
    assert merge[: merge.index("--receipt")] == MERGE


@pytest.mark.parametrize(
    ("cached", "stamped", "status"),
    FrozenList((
        (False, None, 2),
        (True, None, 3),
        (True, "asset_sha256 = 'old'\n", 3),
    )),
)
def test_baseline_refuses_missing_or_stale_cache_before_running(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    *,
    cached: bool,
    stamped: str | None,
    status: int,
) -> None:
    log = fakes(tmp_path, monkeypatch)
    if not cached:
        monkeypatch.delenv("SM_CACHE")
    if stamped is None:
        (tmp_path / INSTALLED).unlink()
    else:
        _ = (tmp_path / INSTALLED).write_text(stamped, encoding="utf-8")
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) == status
    assert calls(log) == ()
    assert not receipt.exists()


def test_a_failed_shard_fails_before_merging(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _ = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("FAILING_SHARD", "1/3")
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) != 0
    lines = capsys.readouterr().out.splitlines()
    assert "::error::shard-1 failed with exit 17" in lines
    assert "shard 1/3 log" in lines
    *_, last = lines
    assert last == "Failed 1: shard-1: shard 1/3 log"
    assert not receipt.exists()


def test_a_failed_witness_fails_with_its_log(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    _ = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("WITNESS_STATUS", "23")
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) != 0
    lines = capsys.readouterr().out.splitlines()
    assert any(line.startswith("::error::witnesses ") for line in lines)
    assert "witness log" in lines
    *_, last = lines
    assert last == (
        "Failed 1: TEST FAILURE test::first at crates/verify/src/replay/first.rs:3:5"
    )
    assert not receipt.exists()


def test_a_failed_transition_check_starts_nothing(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
    capsys: pytest.CaptureFixture[str],
) -> None:
    log = fakes(tmp_path, monkeypatch, transition_status=24)
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) == 24
    assert not capsys.readouterr().out
    assert calls(log) == (TRANSITION,)
    assert not receipt.exists()


@pytest.mark.parametrize(
    ("chosen", "cases", "expected"),
    FrozenList((
        ("", 77, 3),
        ("", 2, 2),
        ("5", 77, 5),
        ("0", 77, 3),
        ("many", 77, 3),
    )),
)
def test_three_shards_run_unless_chosen_and_never_more_than_the_cases(
    chosen: str, cases: int, expected: int
) -> None:
    assert (
        shards(FrozenOrderedDict({"SM_REPLAY_SHARDS": chosen}), cases)
        == expected
    )


@pytest.mark.parametrize(
    ("chosen", "count"), FrozenList((("1", 1), ("8", 8), ("300", 77)))
)
def test_every_shard_is_checked_and_merged_in_order(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, chosen: str, count: int
) -> None:
    _ = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("SM_REPLAY_SHARDS", chosen)
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) == 0
    assert receipt.read_text() == "".join(
        f"{shard}/{count}\n" for shard in range(count)
    )


def test_a_failed_listing_starts_nothing(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("LIST_STATUS", "29")
    receipt = tmp_path / "receipt"
    assert run_baseline(str(receipt)) == 29
    assert calls(log) == (TRANSITION, ("replay", "list", INDEX))
    assert not receipt.exists()


def test_runner_retains_a_failing_cases_observed_receipt(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    _ = fakes(tmp_path, monkeypatch)
    monkeypatch.setenv("REPLAY_STATUS", "19")
    observed = tmp_path / "observed.toml"
    receipt = tmp_path / "run.toml"
    assert run_case(CASE, FrozenList(("--write", str(observed)))) == 19
    assert observed.read_text() == "observed\n"
    aggregate = saved_receipt(receipt)
    assert not aggregate.passed
    digest = sha256(b"observed\n").hexdigest()
    assert aggregate.job == (
        SavedResult(name=CASE, outcome="failed", receipts=(digest,)),
    )
    assert (
        tmp_path / "run.toml.details" / f"{digest}.toml"
    ).read_text() == "observed\n"


def test_raw_case_uses_explicit_sources_without_the_reviewed_baseline(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch, transition_status=23)
    options = FrozenList((
        "--cache",
        "debug-cache",
        "--rom",
        "debug-rom",
        "--native",
        "debug-native",
        "--bundle",
        "debug-bundle",
    ))
    assert run_case(CASE, options, raw=True) == 0
    (command,) = calls(log)
    *head, flag, _ = command
    assert FrozenList(head) == (
        "replay",
        "run",
        INDEX,
        "--case",
        CASE,
        *options,
    )
    assert flag == "--write"


def test_case_builds_and_uses_the_selected_artifact(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    log = fakes(tmp_path, monkeypatch, actual_build=True)
    assert run_case(CASE, FrozenList()) == 0
    preflight, metadata, build, check = calls(log)
    assert preflight == TRANSITION
    assert metadata[:2] == ("cargo", "metadata")
    assert build[:2] == ("cargo", "build")
    assert after(build, "--profile") == "verify"
    assert after(build, "--bin") == "replay"
    assert check[:5] == (*CHECK, "--case", CASE)
    assert saved_receipt(tmp_path / "run.toml").passed
