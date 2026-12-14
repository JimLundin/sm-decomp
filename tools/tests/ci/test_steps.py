import json
from contextlib import nullcontext
from pathlib import Path
lazy from collections.abc import Callable, Mapping, Sequence

import pytest
from sm_tools.ci.core.steps import (
    GUARDS,
    REPLAY,
    TOOLS,
    checks_command,
    latest_receipts,
    missing_checks,
    stale_caches,
)
from sm_tools.ci.shell import steps
from sm_tools.ci.shell.steps import artifacts, caches, unit_of


def line(check: str, status: str, *, language: str = "python") -> str:
    return json.dumps({
        "record": "check",
        "check": check,
        "language": language,
        "scope": ".",
        "key": None,
        "findings": [],
        "status": status,
    })


def terminal(status: str) -> str:
    return json.dumps({"record": "run", "status": status, "errors": []})


PASSED = (
    line("lint", "recorded"),
    terminal("passed"),
    line("format", "recorded", language="rust"),
    terminal("passed"),
)
UNPROVEN = (
    line("lint", "unproven"),
    line("format", "unproven"),
    terminal("failed"),
    *PASSED[2:],
)


@pytest.mark.parametrize(
    ("records", "status", "expected"),
    (
        (PASSED, 0, 0),
        (UNPROVEN, 1, 2),
        ((), 0, None),
        (PASSED[:2], 0, None),
        (PASSED[:-1], 0, None),
        (PASSED + ("{",), 0, None),
        ((*PASSED[:-1], '{"record":"run","status":"passed"}'), 0, None),
        ((line("lint", "failed"), *PASSED[1:]), 0, None),
        (PASSED, 1, None),
        (UNPROVEN, 0, None),
        (UNPROVEN, 2, None),
    ),
)
def test_verify_requires_complete_results_from_both_parts(
    records: tuple[str, ...], status: int, expected: int | None
) -> None:
    assert missing_checks(tuple(map(unit_of, records)), status=status) == expected


def test_verify_does_not_publish_a_missing_count_for_truncated_results(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    def stream(
        command: Sequence[str],
        *,
        cwd: Path | None = None,
        env: Mapping[str, str] | None = None,
        on_line: Callable[[str], None] | None = None,
    ) -> int:
        assert tuple(command) == tuple(checks_command("/s", "verify"))
        assert on_line is not None
        on_line(PASSED[0])
        return 0

    report = tmp_path / "output"
    monkeypatch.setenv("GITHUB_OUTPUT", str(report))
    monkeypatch.setenv("STANDARDS", "/s")
    monkeypatch.setattr(steps, "build_lock", lambda _: nullcontext())
    monkeypatch.setattr(steps, "check_environment", dict)
    monkeypatch.setattr(steps, "stream_checks", stream)
    assert steps.verify() == 2
    assert not report.exists()


def test_commands_use_the_current_standards_cli() -> None:
    prefix = (
        "uv",
        "run",
        "--frozen",
        "-q",
        "--all-packages",
        "--project",
        "/s/checks",
        "python",
        "-I",
        "-m",
        "checks",
    )
    assert tuple(checks_command("/s", "run")) == (*prefix, "run")
    assert tuple(checks_command("/s", "verify")) == (*prefix, "verify")


def test_required_checks_repeat_with_verified_inputs(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    calls: list[tuple[str, ...]] = []

    def run(*command: str, env: Mapping[str, str] | None = None) -> int:
        if (
            command[: len(TOOLS)] == tuple(TOOLS)
            and command[len(TOOLS)] == "run"
        ):
            assert env is not None
            assert env["SM_REPLAY_DATA"] == str(tmp_path)
            assert "SM_REPLAY_BIN" not in env
        calls.append(command)
        return 0

    monkeypatch.setenv("SM_REPLAY_DATA", str(tmp_path))
    monkeypatch.setenv("SM_REPLAY_BIN", "stale-binary")
    monkeypatch.setattr(steps, "nextest_ready", lambda *_: True)
    monkeypatch.setattr(steps, "build_lock", lambda _: nullcontext())
    monkeypatch.setattr(steps, "verified_inputs", lambda _: None)
    monkeypatch.setattr(steps, "streamed", run)
    expected = [
        *((*TOOLS, name, "origin/main") for name in GUARDS),
        *((*TOOLS, "run", *arguments) for arguments in REPLAY),
    ]
    assert steps.required("/s", nightly=False) == 0
    assert steps.required("/s", nightly=False) == 0
    assert calls == expected * 2


def test_required_checks_stop_before_running_with_missing_inputs(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr(steps, "verified_inputs", lambda _: "fixture missing")
    monkeypatch.setattr(
        steps, "streamed", lambda *_: pytest.fail("ran a check")
    )
    assert steps.required("/s", nightly=False) == 3
    assert "fixture missing" in capsys.readouterr().err


def listed(*entries: tuple[int, str, str]) -> bytes:
    return json.dumps([
        {"id": number, "key": key, "createdAt": created}
        for number, key, created in entries
    ]).encode()


def test_stale_caches_are_those_created_before_the_saved_one() -> None:
    listing = listed(
        (3, "cargo-checks-new", "2026-12-06T10:00:00Z"),
        (2, "cargo-checks-old", "2026-12-05T10:00:00Z"),
        (1, "cargo-checks-older", "2026-12-04T10:00:00Z"),
    )
    assert tuple(stale_caches(caches(listing), "cargo-checks-new")) == (2, 1)
    assert tuple(stale_caches(caches(listing), "cargo-checks-old")) == (1,)


def test_no_caches_are_stale_without_the_saved_key() -> None:
    listing = listed((1, "cargo-checks-old", "2026-12-04T10:00:00Z"))
    assert not stale_caches(caches(listing), "cargo-checks-missing")


def artifact(
    number: int, branch: str | None, *, expired: bool = False
) -> dict[str, object]:
    return {
        "id": number,
        "expired": expired,
        "workflow_run": {"head_branch": branch},
    }


def test_latest_receipts_is_mains_first_unexpired_artifact() -> None:
    listing = json.dumps({
        "total_count": 3,
        "artifacts": [
            artifact(5, "feature"),
            artifact(4, "main", expired=True),
            artifact(3, "main"),
            artifact(2, "main"),
        ],
    }).encode()
    assert latest_receipts(artifacts(listing)) == 3
    assert latest_receipts(artifacts(b'{"artifacts": []}')) is None


@pytest.mark.parametrize("decode", [artifacts, caches])
def test_malformed_github_listing_exits_cleanly(
    decode: Callable[[bytes], object],
) -> None:
    with pytest.raises(SystemExit):
        _ = decode(b"null")
