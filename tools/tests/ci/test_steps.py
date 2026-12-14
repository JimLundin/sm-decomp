import json
lazy from collections.abc import Callable

import pytest

from sm_tools.ci.core.steps import (
    SCHEDULED,
    Unit,
    Verified,
    gate_command,
    latest_receipts,
    project_arguments,
    runs_ignored_tests,
    stale_caches,
    verified,
    verify_error,
)
from sm_tools.ci.shell.steps import artifacts, caches, units

RUST_CHECKS = "--checks=format,lint"


def line(unit: str, status: str) -> str:
    return json.dumps({"unit": unit, "status": status, "record": "unit"})


def test_verified_counts_unproven_units_and_needs_the_rom_for_a_rom_suite() -> (
    None
):
    log = "\n".join((
        "plan: lint run",
        line("lint", "unproven"),
        line("format", "passed"),
        line("replay", "unproven"),
        "{not json",
    ))
    assert verified(units(log)) == Verified(2, rom=True)
    assert verified(units(log)).outputs() == "missing=2\nrom=true\n"


def test_verified_without_a_rom_suite_writes_no_rom_line() -> None:
    log = "\n".join((line("lint", "unproven"), line("faults", "passed")))
    assert verified(units(log)).outputs() == "missing=1\n"


def test_scheduled_runs_mark_every_unit_missing() -> None:
    assert SCHEDULED == "missing=all\nrom=true\n"


def test_verify_error_only_when_a_failure_names_no_missing_unit() -> None:
    assert verify_error("rust", 0, ()) is None
    assert verify_error("rust", 1, (Unit("lint", "unproven"),)) is None
    error = verify_error("python", 2, units("Traceback"))
    assert error == (
        "::error::python --verify failed without naming a missing unit (status 2)"
    )


def test_gate_commands_follow_the_language() -> None:
    rust = project_arguments("rust", RUST_CHECKS, "abc123")
    assert tuple(rust) == (RUST_CHECKS, "--duplication-base=abc123", ".")
    assert tuple(project_arguments("rust", RUST_CHECKS, None)) == (
        RUST_CHECKS,
        ".",
    )
    assert tuple(project_arguments("python", RUST_CHECKS, "abc123")) == (
        "tools",
    )
    command = gate_command(
        "/s", "python", ("release", "--no-cache"), ("tools",)
    )
    assert tuple(command) == (
        "uv",
        "run",
        "--frozen",
        "-q",
        "--project",
        "/s/checks",
        "python",
        "-I",
        "-m",
        "checks",
        "gate",
        "python",
        "release",
        "--no-cache",
        "tools",
    )


def listed(*entries: tuple[int, str, str]) -> bytes:
    return json.dumps([
        {"id": number, "key": key, "createdAt": created}
        for number, key, created in entries
    ]).encode()


def test_only_the_rust_gate_with_release_tests_runs_the_ignored_tests() -> None:
    release = "--checks=format,test,test-release,duplication"
    assert runs_ignored_tests("rust", release)
    assert runs_ignored_tests("rust", "--checks=test-release")
    assert not runs_ignored_tests("python", release)
    assert not runs_ignored_tests("rust", RUST_CHECKS)
    assert not runs_ignored_tests("rust", "--suite=test-release")
    assert not runs_ignored_tests("rust", "--checks=test-release-notes")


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
