import json

from sm_tools.ci.core.steps import (
    SCHEDULED,
    Unit,
    Verified,
    checks_command,
    failed,
    latest_receipts,
    stale_caches,
    verified,
    verify_error,
)
from sm_tools.ci.shell.steps import artifacts, caches, units


def line(check: str, status: str, reason: str | None = None) -> str:
    return json.dumps({
        "language": "rust",
        "kind": "check",
        "check": check,
        "scope": ".",
        "status": status,
        "reason": {"text": reason, "fix": None} if reason else None,
        "record": "check",
    })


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
    assert verified(units(log)) == Verified(missing=2, rom=True)
    assert verified(units(log)).outputs() == "missing=2\nrom=true\n"


def test_verified_without_a_rom_suite_writes_no_rom_line() -> None:
    log = "\n".join((line("lint", "unproven"), line("faults", "passed")))
    assert verified(units(log)).outputs() == "missing=1\n"


def test_scheduled_runs_mark_every_unit_missing() -> None:
    assert SCHEDULED == "missing=all\nrom=true\n"


def test_verify_error_only_when_a_failure_names_no_missing_check() -> None:
    assert verify_error(0, found=()) is None
    assert (
        verify_error(1, found=(Unit(check="lint", status="unproven"),)) is None
    )
    error = verify_error(2, found=units("Traceback"))
    assert error == (
        "::error::checks verify failed without naming a missing check (status 2)"
    )


def test_the_summary_names_each_failed_check_with_its_reason() -> None:
    log = "\n".join((
        line("lint", "passed"),
        line("rules", "failed", "3 findings"),
        json.dumps({
            "status": "failed",
            "errors": [],
            "logs": "/l",
            "record": "run",
        }),
    ))
    assert tuple(failed(units(log))) == ("rust rules . failed: 3 findings",)


def test_checks_commands_run_the_pinned_standards() -> None:
    assert tuple(checks_command("/s", "verify")) == (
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
        "verify",
    )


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
    assert tuple(stale_caches(caches(listing), key="cargo-checks-new")) == (
        2,
        1,
    )
    assert tuple(stale_caches(caches(listing), key="cargo-checks-old")) == (1,)


def test_no_caches_are_stale_without_the_saved_key() -> None:
    listing = listed((1, "cargo-checks-old", "2026-12-04T10:00:00Z"))
    assert not stale_caches(caches(listing), key="cargo-checks-missing")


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
