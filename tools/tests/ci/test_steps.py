from json import dumps
from os import environ, pathsep
from pathlib import Path
from sys import executable
from typing import Final

import pytest
from checks.plan.receipts import IMPORTED, RECEIPT
from checks.runtime.process import ProcessResult, run
from std.collections import FrozenList, FrozenOrderedDict
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.replay_data import INSTALLED, ManifestDigest, Pins, stamp
from sm_tools.core.ci.steps import (
    GUARDS,
    REPLAY,
    TOOLS,
    checks_command,
    stale_caches,
    verification,
)
from sm_tools.shell.application.process import timed
from sm_tools.shell.interfaces.ci.replay_data import (
    FILE_DIGESTS,
    file_digests,
    sha256,
)
from sm_tools.shell.interfaces.ci.steps import (
    LOCAL_RUST_TESTS,
    SourcePart,
    caches,
    fresh_rust_tests,
    rust_source_checks,
    unit_of,
)
from sm_tools.shell.interfaces.git import git
from sm_tools.shell.interfaces.tool_pins.cli import standalone_version


def line(check: str, status: str, *, language: str = "python") -> str:
    return dumps(
        FrozenOrderedDict.of({
            "record": "check",
            "check": check,
            "kind": "check",
            "reason": None,
            "logged": None,
            "language": language,
            "scope": ".",
            "key": None,
            "findings": (),
            "status": status,
        }),
        default=dict,
    )


def terminal(status: str) -> str:
    return dumps(
        FrozenOrderedDict.of({
            "record": "run",
            "status": status,
            "errors": (),
            "logs": "/fixture",
            "indexing": FrozenOrderedDict.of({"refreshes": 1, "seconds": 0.25}),
        }),
        default=dict,
    )


BOOLEAN_VALUES: Final = (False, True)
PASSED: Final = (
    line("lint", "recorded"),
    terminal("passed"),
    line("format", "recorded", language="typescript"),
    terminal("passed"),
    line("format", "recorded", language="rust"),
    terminal("passed"),
)
UNPROVEN: Final = (
    line("lint", "unproven"),
    line("format", "unproven"),
    terminal("failed"),
    *PASSED[2:],
)


@pytest.mark.parametrize(
    ("records", "status", "expected"),
    FrozenList(
        (PASSED, 0, 0),
        (UNPROVEN, 1, 2),
        ((), 0, None),
        (PASSED[:2], 0, None),
        (PASSED[:-1], 0, None),
        ((*PASSED, "{"), 0, None),
        ((*PASSED[:-1], '{"record":"run","status":"passed"}'), 0, None),
        ((line("lint", "failed"), *PASSED[1:]), 0, None),
        (PASSED, 1, None),
        (UNPROVEN, 0, None),
        (UNPROVEN, 2, None),
    ),
)
def test_verify_requires_complete_results_from_both_parts(
    records: OrderedSequence[str],
    status: int,
    expected: int | None,
) -> None:
    units = FrozenList.of(map(unit_of, records))
    result = verification(units, status=status)
    assert (result.missing if result is not None else None) == expected


def command(
    root: Path,
    instruction: str,
    variables: OrderedMapping[str, str],
) -> ProcessResult:
    return run(
        executable,
        "-c",
        f"""from sm_tools.core.ci.replay_data import Pins
from sm_tools.shell.interfaces.ci import steps
raise SystemExit({instruction})
""",
        cwd=str(root),
        env=FrozenOrderedDict.of({**environ, **variables}),
    )


def test_verify_does_not_publish_a_missing_count_for_truncated_results(
    tmp_path: Path,
) -> None:
    initialized = run("git", "init", "-q", cwd=str(tmp_path))
    assert initialized.returncode == 0, initialized.stderr
    install = tmp_path / "installed"
    pins = toy_install(install)
    report = tmp_path / "output"
    first, *_ = PASSED
    invoked = tmp_path / "invoked"
    fake_uv = tmp_path / "uv"
    _ = fake_uv.write_text(
        f"""#!/bin/sh
[ "$*" = 'run --frozen -q --all-packages --project /s/checks python -I -m checks verify' ] || exit 99
printf '%s\n' '{first}'
touch '{invoked}'
""",
        encoding="utf-8",
    )
    fake_uv.chmod(0o755)
    done = command(
        tmp_path,
        f"steps.verify(pins={pins!r})",
        FrozenOrderedDict.of({
            "GITHUB_OUTPUT": str(report),
            "SM_REPLAY_DATA": str(install),
            "STANDARDS": "/s",
            "GH_TOKEN": "fixture",
            "PATH": pathsep.join((str(tmp_path), environ.get("PATH", ""))),
        }),
    )
    assert done.returncode == 2, done.stderr
    assert invoked.exists()
    assert not report.exists()


def test_verify_refuses_damaged_fixtures_before_consulting_passes(
    tmp_path: Path,
) -> None:
    initialized = run("git", "init", "-q", cwd=str(tmp_path))
    assert initialized.returncode == 0, initialized.stderr
    install = tmp_path / "installed"
    pins = toy_install(install)
    _ = (install / "native/example").write_text("changed", encoding="utf-8")
    invoked = tmp_path / "invoked"
    write_executable(tmp_path / "uv", f"#!/bin/sh\ntouch '{invoked}'\n")
    report = tmp_path / "output"
    done = command(
        tmp_path,
        f"steps.verify(pins={pins!r})",
        FrozenOrderedDict.of({
            **required_environment(tmp_path, install),
            "GITHUB_OUTPUT": str(report),
            "GH_TOKEN": "fixture",
        }),
    )
    assert done.returncode == 3
    assert not invoked.exists()
    assert not report.exists()


@pytest.mark.parametrize(
    ("records", "status", "expected"),
    FrozenList(
        (PASSED, 0, "missing=0\nrust_tests=false\n"),
        (UNPROVEN, 1, "missing=2\nrust_tests=false\n"),
        (
            (
                *PASSED[:4],
                line("lint", "unproven", language="rust"),
                line("test", "recorded", language="rust"),
                terminal("failed"),
            ),
            1,
            "missing=1\nrust_tests=false\n",
        ),
        (
            (
                line("test", "unproven", language="rust"),
                terminal("failed"),
                *PASSED[:4],
            ),
            1,
            "missing=1\nrust_tests=true\n",
        ),
    ),
)
def test_verify_requests_a_build_only_for_unproven_rust_tests(
    tmp_path: Path,
    records: OrderedSequence[str],
    status: int,
    expected: str,
) -> None:
    report = tmp_path / "output"
    listing = "\n".join(records)
    write_executable(
        tmp_path / "uv",
        f"#!/bin/sh\nprintf '%s\\n' '{listing}'\nexit {status}\n",
    )
    done = command(
        tmp_path,
        "steps.publish_verification(steps.check_environment())",
        FrozenOrderedDict.of({
            "GITHUB_OUTPUT": str(report),
            "GH_TOKEN": "fixture",
            "PATH": pathsep.join((str(tmp_path), environ.get("PATH", ""))),
        }),
    )
    assert done.returncode == 0, done.stderr
    assert report.read_text(encoding="utf-8") == expected


@pytest.mark.parametrize(
    "scenario",
    FrozenList(
        "receipt",
        "imported",
        "trial",
        "other-pin",
        "no-test",
        "manual",
        "main",
        "local",
    ),
)
def test_hosted_plan_preserves_a_possible_pass(
    tmp_path: Path,
    scenario: str,
) -> None:
    fixture_checkout(tmp_path)
    plan_checkout(tmp_path, scenario)
    event = FrozenOrderedDict.of({
        "manual": "workflow_dispatch",
        "main": "push",
    }).get(scenario, "pull_request")
    imported = (
        FrozenOrderedDict.of({IMPORTED: "fixture"})
        if scenario == "imported"
        else FrozenOrderedDict[str, str]()
    )
    assert not fresh_rust_tests(
        tmp_path,
        FrozenOrderedDict.of({
            **imported,
            "GITHUB_EVENT_NAME": event,
            "GITHUB_RUN_ATTEMPT": "1",
            "RUNNER_ENVIRONMENT": "self-hosted"
            if scenario == "local"
            else "github-hosted",
            "STANDARDS_TRIAL_PROFILES": "rust-format"
            if scenario == "trial"
            else "",
        }),
    )


def plan_checkout(tmp_path: Path, scenario: str) -> None:
    revision = "other" if scenario == "other-pin" else LOCAL_RUST_TESTS
    _ = (tmp_path / "pyproject.toml").write_text(
        f'[tool.uv.sources.checks]\nrev = "{revision}"\n', encoding="utf-8"
    )
    if scenario == "no-test":
        config = tmp_path / "checks.toml"
        _ = config.write_text(
            config.read_text(encoding="utf-8").replace(
                '["lint", "test"]', '["lint"]'
            ),
            encoding="utf-8",
        )
    if scenario == "receipt":
        _ = (tmp_path / ".git" / RECEIPT).write_text("{}", encoding="utf-8")


def plan_lookup(tmp_path: Path, scenario: str) -> None:
    match scenario:
        case "incomplete":
            records, status = PASSED[:-1], 0
        case "partial":
            records, status = UNPROVEN, 1
        case "rust":
            records, status = (
                (
                    *PASSED[:4],
                    line("test", "unproven", language="rust"),
                    terminal("failed"),
                ),
                1,
            )
        case _:
            records, status = PASSED, 0
    listing = "\n".join(records)
    write_executable(
        tmp_path / "uv",
        f"""#!/bin/sh
[ "${{11}}" = verify ] || exit 99
touch '{tmp_path / "invoked"}'
printf '%s\\n' '{listing}'
exit {status}
""",
    )


@pytest.mark.parametrize(
    ("scenario", "expected"),
    FrozenList(
        ("fresh", "run_checks=true\nrust_tests=true\n"),
        ("retry", "run_checks=false\nrust_tests=false\n"),
        ("partial", "run_checks=true\nrust_tests=false\n"),
        ("rust", "run_checks=true\nrust_tests=true\n"),
        ("incomplete", ""),
    ),
)
def test_hosted_plan_decides_the_build_before_checks(
    tmp_path: Path,
    scenario: str,
    expected: str,
) -> None:
    fixture_checkout(tmp_path)
    install = tmp_path / "installed"
    pins = toy_install(install)
    report = tmp_path / "output"
    plan_checkout(tmp_path, scenario)
    plan_lookup(tmp_path, scenario)
    done = command(
        tmp_path,
        f"steps.verify(mode='plan', pins={pins!r})",
        FrozenOrderedDict.of({
            **required_environment(tmp_path, install),
            "GH_TOKEN": "fixture",
            "GITHUB_EVENT_NAME": "pull_request",
            "GITHUB_OUTPUT": str(report),
            "GITHUB_RUN_ATTEMPT": "1" if scenario == "fresh" else "2",
            "RUNNER_ENVIRONMENT": "github-hosted",
            "STANDARDS_TRIAL_PROFILES": "",
        }),
    )
    assert (tmp_path / "invoked").exists() == (scenario != "fresh"), done.stderr
    if expected:
        assert done.returncode == 0, done.stderr
        assert report.read_text(encoding="utf-8") == expected
    else:
        assert done.returncode == 2, done.stderr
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
    assert FrozenList.of(checks_command("/s", "run")) == (*prefix, "run")
    assert FrozenList.of(checks_command("/s", "verify")) == (*prefix, "verify")


def required_environment(
    root: Path,
    install: Path,
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict.of({
        "PATH": pathsep.join((str(root), environ.get("PATH", ""))),
        "SM_REPLAY_DATA": str(install),
        "SM_REPLAY_BIN": "stale-binary",
        "DUPLICATION_BASE": "origin/main",
    })


def write_executable(path: Path, text: str) -> None:
    _ = path.write_text(text, encoding="utf-8")
    path.chmod(0o755)


def test_environment_without_a_ci_token_bounds_the_gh_probe(
    tmp_path: Path,
) -> None:
    called = tmp_path / "called"
    write_executable(
        tmp_path / "gh",
        f"""#!/bin/sh
[ "$*" = 'auth token' ] || exit 99
touch '{called}'
exec sleep 10
""",
    )
    probe = """
from os import environ
from sm_tools.shell.interfaces.ci.steps import check_environment

environ.pop("GH_TOKEN", None)
environ.pop("GITHUB_TOKEN", None)
environment = check_environment(token_timeout=0.1)
assert "GH_TOKEN" not in environment
assert "GITHUB_TOKEN" not in environment
"""
    done = timed(
        executable,
        "-c",
        probe,
        timeout=5,
        env=FrozenOrderedDict.of({
            "PATH": pathsep.join((str(tmp_path), environ.get("PATH", "")))
        }),
    )
    assert done.returncode == 0, done.stderr
    assert called.exists()


def toy_install(install: Path) -> Pins:
    for name in ("cache", "native"):
        folder = install / name
        folder.mkdir(parents=True)
        _ = (folder / "example").write_text("fixture", encoding="utf-8")
    rom = install / "sm.smc"
    _ = rom.write_bytes(b"fixture ROM")
    manifest = install / FILE_DIGESTS
    _ = manifest.write_text(file_digests(install), encoding="utf-8")
    pins = Pins(
        rom=sha256(rom), asset="f" * 64, files=ManifestDigest(sha256(manifest))
    )
    _ = (install / INSTALLED).write_text(stamp(pins), encoding="utf-8")
    return pins


@pytest.mark.parametrize("nightly", BOOLEAN_VALUES)
def test_required_checks_repeat_with_verified_inputs(
    tmp_path: Path,
    *,
    nightly: bool,
) -> None:
    initialized = run("git", "init", "-q", cwd=str(tmp_path))
    assert initialized.returncode == 0, initialized.stderr
    write_nextest_pin(tmp_path, "1.2.3")
    write_executable(
        tmp_path / "cargo", "#!/bin/sh\necho 'cargo-nextest 1.2.3'\n"
    )
    install = tmp_path / "installed"
    pins = toy_install(install)
    log = tmp_path / "calls"
    write_executable(
        tmp_path / "uv",
        f"""#!/bin/sh
if [ "$5" = run ]; then
    [ "$SM_REPLAY_DATA" = '{install}' ] || exit 91
    [ -z "${{SM_REPLAY_BIN+x}}" ] || exit 92
fi
printf '%s\n' "uv $*" >> '{log}'
if [ "$6" = played ]; then exit 17; fi
""",
    )
    expected = (
        *(" ".join((*TOOLS, name, "origin/main")) for name in GUARDS),
        *((" ".join((*TOOLS, "run", "played")),) if nightly else ()),
        *(" ".join((*TOOLS, "run", *arguments)) for arguments in REPLAY),
    )
    variables = required_environment(tmp_path, install)
    instruction = (
        f"steps.required({str(tmp_path)!r}, nightly={nightly!r}, pins={pins!r})"
    )
    for _ in range(2):
        done = command(tmp_path, instruction, variables)
        assert done.returncode == (17 if nightly else 0), done.stderr
    assert (
        FrozenList.of(log.read_text(encoding="utf-8").splitlines())
        == expected * 2
    )


def test_required_checks_stop_before_running_with_missing_inputs(
    tmp_path: Path,
) -> None:
    initialized = run("git", "init", "-q", cwd=str(tmp_path))
    assert initialized.returncode == 0, initialized.stderr
    log = tmp_path / "started"
    for tool in ("cargo", "uv"):
        write_executable(tmp_path / tool, f"#!/bin/sh\ntouch '{log}'\n")
    install = tmp_path / "missing"
    done = command(
        tmp_path,
        f"steps.required({str(tmp_path)!r}, nightly=False)",
        required_environment(tmp_path, install),
    )
    assert done.returncode == 3
    assert not log.exists()


def cache(
    number: int,
    key: str,
    created: str,
) -> FrozenOrderedDict[str, object]:
    return FrozenOrderedDict.of({
        "id": number,
        "key": key,
        "createdAt": created,
        "sizeInBytes": 4,
    })


def listed(*entries: FrozenOrderedDict[str, object]) -> bytes:
    return dumps(entries, default=dict).encode()


def test_stale_caches_are_those_created_before_the_saved_one() -> None:
    listing = listed(
        cache(3, "cargo-checks-new", "2026-12-06T10:00:00Z"),
        cache(2, "cargo-checks-old", "2026-12-05T10:00:00Z"),
        cache(1, "cargo-checks-older", "2026-12-04T10:00:00Z"),
    )
    entries = caches(listing)
    assert FrozenList.of(stale_caches(entries, "cargo-checks-new")) == (
        2,
        1,
    )
    assert FrozenList.of(stale_caches(entries, "cargo-checks-old")) == (1,)


def test_no_caches_are_stale_without_the_saved_key() -> None:
    listing = listed(cache(1, "cargo-checks-old", "2026-12-04T10:00:00Z"))
    assert not stale_caches(caches(listing), "cargo-checks-missing")


def write_nextest_pin(folder: Path, version: str) -> None:
    _ = (folder / "checks.toml").write_text(
        f'[budgets]\nfast = 180\nslow = 300\nmutation = 120\ngate = 300\n[tools.NEXTEST]\nversion = "{version}"\ninstall = "cargo install cargo-nextest"\n',
        encoding="utf-8",
    )


def test_tool_pin_lookup_ignores_other_pins(tmp_path: Path) -> None:
    write_nextest_pin(tmp_path, "0.9.120")
    assert standalone_version(tmp_path, "NEXTEST") == "0.9.120"
    assert standalone_version(tmp_path, "SCC") is None
    _ = (tmp_path / "checks.toml").write_bytes(b"\xff")
    assert standalone_version(tmp_path, "NEXTEST") is None


def test_gh_cache_refuses_an_invalid_id() -> None:
    with pytest.raises(SystemExit):
        _ = caches(b'[{"id":"4","key":"new","createdAt":"2026-12-06"}]')


def fixture_checkout(root: Path) -> None:
    initialized = run("git", "init", "-q", cwd=str(root))
    assert initialized.returncode == 0, initialized.stderr
    _ = (root / "checks.toml").write_text(
        """[[part]]
language = "rust"
path = "."
checks = ["lint", "test"]
test-files = ["SM_ROM"]
test-trees = ["SM_CACHE"]
[[part]]
language = "typescript"
path = "dashboard"
[[part]]
language = "python"
path = "tools"
checks = ["lint", "test"]
""",
        encoding="utf-8",
    )
    dashboard = root / "dashboard"
    dashboard.mkdir()
    _ = (dashboard / "package.json").write_text(
        '{"private":true}', encoding="utf-8"
    )
    _ = (dashboard / "package-lock.json").write_text(
        '{"lockfileVersion":3,"packages":{"":{}}}', encoding="utf-8"
    )
    added = run("git", "add", "checks.toml", "dashboard", cwd=str(root))
    assert added.returncode == 0, added.stderr
    committed = run(
        "git",
        "-c",
        "user.name=Fixture",
        "-c",
        "user.email=fixture@invalid",
        "commit",
        "-qm",
        "fixture",
        cwd=str(root),
    )
    assert committed.returncode == 0, committed.stderr


def fake_fixture_checker(root: Path, install: Path) -> None:
    records = root / "verified.jsonl"
    _ = records.write_text("\n".join(PASSED) + "\n", encoding="utf-8")
    write_executable(
        root / "uv",
        f"""#!/bin/sh
set -eu
if [ "$1" = sync ]; then
    test -z "${{SM_ROM+x}}"
    exit 0
fi
test "$SM_ROM" = '{install / "sm.smc"}'
test "$SM_CACHE" = '{install / "cache"}'
test "$SM_LOCK" = "$PWD/scenarios/locks/lsnes.toml"
test -z "${{SM_PLAYED+x}}"
test -z "${{SM_SEARCH_EXPECT_FAULT+x}}"
if flock -n -x '{install.parent / ".replay-data.lock"}' true; then
    exit 86
fi
printf '%s\n' "${{11}}" >> '{root / "actions"}'
if [ "${{11}}" = verify ]; then
    cat '{records}'
fi
""",
    )


@pytest.mark.parametrize("isolated", BOOLEAN_VALUES)
def test_trusted_checks_run_and_verify_with_one_fixture_lease(
    tmp_path: Path,
    *,
    isolated: bool,
) -> None:
    fixture_checkout(tmp_path)
    install = tmp_path / "installed"
    pins = toy_install(install)
    fake_fixture_checker(tmp_path, install)
    write_executable(
        tmp_path / "cargo",
        f"""#!/bin/sh
set -eu
test "$PWD" != '{tmp_path}'
test -f checks.toml
if [ "$*" = "fetch --locked" ]; then
    echo fetch >> '{tmp_path / "actions"}'
    exit 0
fi
test "$*" = "nextest run --workspace --locked --no-run"
echo build >> '{tmp_path / "actions"}'
""",
    )
    entry = "isolated_checks" if isolated else "checks"
    done = command(
        tmp_path,
        f"steps.{entry}('/s', pins={pins!r})",
        FrozenOrderedDict.of({
            **required_environment(tmp_path, install),
            "GH_TOKEN": "fixture",
            "SM_PLAYED": "diagnostic",
            "SM_SEARCH_EXPECT_FAULT": "diagnostic",
        }),
    )
    assert done.returncode == 0, done.stderr
    timings = FrozenList.of(
        label
        for label, _, _ in (
            line.partition(" seconds=") for line in done.stderr.splitlines()
        )
        if label.startswith("TIMING ci ")
    )
    assert timings[-3:] == (
        "TIMING ci dashboard-dependencies",
        "TIMING ci checks-run",
        "TIMING ci checks-verify",
    )
    expected = "fetch\nbuild\nrun\nverify\n" if isolated else "run\nverify\n"
    assert (tmp_path / "actions").read_text(encoding="utf-8") == expected


@pytest.mark.parametrize(
    "instruction",
    FrozenList(
        "steps.simple_step('build-tests')",
        "steps.isolated_checks('/s')",
    ),
)
def test_a_failed_rust_build_stops_before_running_checks(
    tmp_path: Path,
    instruction: str,
) -> None:
    fixture_checkout(tmp_path)
    write_executable(tmp_path / "uv", '#!/bin/sh\n[ "$1" = sync ] || exit 91\n')
    write_executable(
        tmp_path / "cargo",
        '#!/bin/sh\n[ "$*" = "fetch --locked" ] || exit 17\n',
    )
    environment = required_environment(tmp_path, tmp_path / "missing")
    done = command(tmp_path, instruction, environment)
    assert done.returncode == 17, done.stderr


def test_fork_source_excludes_only_the_private_rust_tests(
    tmp_path: Path,
) -> None:
    fixture_checkout(tmp_path)
    fetch_cargo(tmp_path)
    original = (tmp_path / "checks.toml").read_bytes()
    records = tmp_path / "verified.jsonl"
    _ = records.write_text("\n".join(PASSED) + "\n", encoding="utf-8")
    write_executable(
        tmp_path / "uv",
        f"""#!{executable}
from pathlib import Path
from sys import argv
from os import environ
from tomllib import loads
if argv[1] == "sync":
    raise SystemExit(0)
assert Path("fetched").exists()
config = loads(Path("checks.toml").read_text())
rust, dashboard, python = config["part"]
assert dashboard == {{"language": "typescript", "path": "dashboard"}}
assert rust["test-files"] == ["SM_ROM"]
assert rust["test-trees"] == ["SM_CACHE"]
assert rust["checks"] == ["lint"]
assert python["checks"] == ["lint", "test"]
assert "GH_TOKEN" not in environ and "GITHUB_TOKEN" not in environ
assert not {{"SM_REPLAY_DATA", "SM_ROM", "SM_ROM_KEY", "SM_CACHE", "SM_LOCK"}} & environ.keys()
assert not {{"SM_AUDIO_NATIVE", "SM_CONNECTED_SOURCE", "SM_SEARCH_PACKET", "SM_TOUCH_PACKET"}} & environ.keys()
with Path({str(tmp_path / "actions")!r}).open("a", encoding="utf-8") as log:
    print(argv[11], file=log)
if argv[11] == "verify":
    print(Path({str(records)!r}).read_text(), end="")
""",
    )
    done = command(
        tmp_path,
        "steps.configured_step('checks', ('/s', '--isolated', '--source-only'))",
        FrozenOrderedDict.of({
            **required_environment(tmp_path, tmp_path / "missing"),
            "GH_TOKEN": "fixture",
            "GITHUB_TOKEN": "fixture",
            "SM_ROM": "private-path",
            "SM_ROM_KEY": "fixture-key",
            "SM_CACHE": "private-cache",
            "SM_LOCK": "private-lock",
            "SM_AUDIO_NATIVE": "private-audio",
            "SM_CONNECTED_SOURCE": "private-source",
            "SM_SEARCH_PACKET": "private-search",
            "SM_TOUCH_PACKET": "private-touch",
        }),
    )
    assert done.returncode == 0, done.stderr
    assert (tmp_path / "actions").read_text(encoding="utf-8") == "run\nverify\n"
    assert (tmp_path / "checks.toml").read_bytes() == original


def fetch_cargo(root: Path) -> None:
    write_executable(
        root / "cargo",
        f"""#!{executable}
from os import environ
from pathlib import Path
from sys import argv
assert argv[1:] == ["fetch", "--locked"]
assert not {{"GH_TOKEN", "GITHUB_TOKEN", "SM_ROM", "SM_REPLAY_DATA"}} & environ.keys()
assert Path(".git").is_dir() and not Path("cargo").exists()
Path("fetched").touch(exist_ok=False)
""",
    )


@pytest.mark.parametrize(
    ("records", "status", "expected"),
    FrozenList(
        ((line("rules", "passed", language="rust"), terminal("passed")), 0, 0),
        ((line("rules", "failed", language="rust"), terminal("failed")), 1, 1),
        (
            (
                '{"record":"check","language":"rust","check":"rules","status":"passed","findings":[{"rule":"tuple-ours","message":"example"}]}',
                terminal("passed"),
            ),
            0,
            2,
        ),
        ((line("rules", "passed", language="rust"),), 0, 2),
        ((line("lint", "passed", language="rust"), terminal("passed")), 0, 2),
        ((), 0, 2),
        ((), 7, 7),
    ),
)
def test_rust_audit_requires_a_complete_isolated_rules_run(
    tmp_path: Path,
    records: OrderedSequence[str],
    status: int,
    expected: int,
) -> None:
    fixture_checkout(tmp_path)
    config = tmp_path / "checks.toml"
    _ = config.write_text("uncommitted", encoding="utf-8")
    report = "".join(f"{record}\n" for record in records)
    fetch_cargo(tmp_path)
    write_executable(
        tmp_path / "uv",
        f"""#!{executable}
from os import environ
from pathlib import Path
from sys import argv
from tomllib import loads
assert not {{"GH_TOKEN", "GITHUB_TOKEN", "SM_ROM", "SM_REPLAY_DATA", "UV_PROJECT_ENVIRONMENT"}} & environ.keys()
if argv[1] == "sync":
    assert argv[2:] == ["--locked", "--all-packages", "--all-groups", "--quiet"]
    Path(".venv").mkdir()
    raise SystemExit(0)
assert Path(".venv").is_dir() and Path("fetched").exists()
assert argv[5:7] == ["--project", "/s/checks"]
assert argv[10:] == ["checks", "run", "--static", "."]
rust, dashboard, python = loads(Path("checks.toml").read_text())["part"]
assert rust["checks"] == ["rules"] and rust["path"] == "."
assert python["checks"] == ["lint", "test"]
assert "checks" not in dashboard
assert str(Path.cwd().parent / "notes.git") in Path(".git/config").read_text()
print({report!r}, end="")
raise SystemExit({status})
""",
    )
    done = command(
        tmp_path,
        "steps.simple_step('rust-audit')",
        FrozenOrderedDict.of({
            **required_environment(tmp_path, tmp_path / "missing"),
            "GH_TOKEN": "fixture",
            "GITHUB_TOKEN": "fixture",
            "SM_ROM": "private-path",
            "STANDARDS": "/s",
            "UV_PROJECT_ENVIRONMENT": "/other",
        }),
    )
    assert done.returncode == expected, done.stderr
    assert done.stdout == report
    assert config.read_text(encoding="utf-8") == "uncommitted"


@pytest.mark.parametrize(
    "part",
    FrozenList(
        SourcePart(language="rust"),
        SourcePart(language="rust", checks=FrozenList[str]()),
        SourcePart(
            language="rust",
            checks=FrozenList("test"),
        ),
    ),
)
def test_source_requires_an_explicit_rust_selection(part: SourcePart) -> None:
    with pytest.raises(SystemExit, match="explicit checks"):
        _ = rust_source_checks(part)


def comparison_checkout(root: Path, standards: Path) -> None:
    fixture_checkout(standards)
    pin = git(str(standards), "rev-parse", "HEAD").stdout.strip()
    fixture_checkout(root)
    _ = (root / "pyproject.toml").write_text(
        f'[tool.uv.sources]\nchecks = {{ rev = "{pin}" }}\n', encoding="utf-8"
    )
    old, new = root / "old.rs", root / "new.rs"
    _ = old.write_text("fn unchanged() {}\n", encoding="utf-8")
    git(str(root), "add", "pyproject.toml", "old.rs").check_returncode()
    git(str(root), "commit", "-qm", "base").check_returncode()
    _ = old.rename(new)
    _ = new.write_text("// added\nfn unchanged() {}\n", encoding="utf-8")
    git(str(root), "add", "-A").check_returncode()
    git(str(root), "commit", "-qm", "head").check_returncode()
    _ = new.write_text("uncommitted", encoding="utf-8")


def test_rust_comparison_scans_only_committed_sources(tmp_path: Path) -> None:
    root, standards = tmp_path / "repo", tmp_path / "standards"
    root.mkdir()
    standards.mkdir()
    comparison_checkout(root, standards)
    fetch_cargo(root)
    write_executable(
        root / "uv",
        f"""#!{executable}
from json import dumps
from os import environ
from pathlib import Path
from sys import argv
from tomllib import loads
assert not {{"GH_TOKEN", "GITHUB_TOKEN", "SM_ROM", "SM_REPLAY_DATA", "RUSTUP_TOOLCHAIN", "CARGO_REGISTRY_TOKEN"}} & environ.keys()
assert not Path("uv").exists()
if argv[1] == "sync":
    raise SystemExit(0)
assert Path("fetched").exists()
assert argv[5:7] == ["--project", "{standards}/checks"]
assert argv[10:] == ["checks", "run", "--static", "."]
assert loads(Path("checks.toml").read_text())["part"][0]["checks"] == ["rules"]
probe = Path("crates/app/tests/audit_controls.rs")
assert "unwrap_or_default" in probe.read_text()
def row(rule, line, path=probe):
    return dict(rule=rule, line=line, message="report", path=str(path))
rows = [row("construct-item-type", 1), row("discarded-result-error", 5)]
if Path("old.rs").exists():
    rows.append(row("first", 1, "old.rs"))
else:
    assert Path("new.rs").read_text().startswith("// added")
    rows.extend([row("first", 2, "new.rs"), row("second", 1, "new.rs")])
print(dumps(dict(record="check", language="rust", check="rules", scope=".", status="failed", reason=None, findings=rows)))
print(dumps(dict(record="run", status="failed", errors=[])))
raise SystemExit(1)
""",
    )
    done = command(
        root,
        "steps.report_step(('rust-compare', 'HEAD^', 'delta.md'))",
        FrozenOrderedDict.of({
            **required_environment(root, tmp_path / "missing"),
            "STANDARDS": str(standards),
            "GH_TOKEN": "fixture",
            "GITHUB_TOKEN": "fixture",
            "CARGO_REGISTRY_TOKEN": "fixture",
            "SM_ROM": "private-path",
            "RUSTUP_TOOLCHAIN": "outside",
        }),
    )
    assert done.returncode == 0, done.stderr
    report = (root / "delta.md").read_text(encoding="utf-8")
    assert report.startswith(done.stdout)
    assert "| **Total** | | 1 | 0 | 1 | 1 | 0 | 0 |" in done.stdout
    assert "- new.rs:1 · second · report" in report
    assert "audit_controls" not in report
    assert not (root / "crates").exists()
    assert (root / "new.rs").read_text(encoding="utf-8") == "uncommitted"


def test_rust_comparison_stops_on_a_failed_fetch(tmp_path: Path) -> None:
    root, standards = tmp_path / "repo", tmp_path / "standards"
    root.mkdir()
    standards.mkdir()
    comparison_checkout(root, standards)
    write_executable(root / "cargo", "#!/bin/sh\nexit 101\n")
    write_executable(
        root / "uv",
        f"""#!/bin/sh
if [ "$1" = sync ]; then exit 0; fi
touch '{tmp_path / "scanned"}'
exit 1
""",
    )
    done = command(
        root,
        "steps.report_step(('rust-compare', 'HEAD^', 'delta.md'))",
        FrozenOrderedDict.of({
            **required_environment(root, tmp_path / "missing"),
            "STANDARDS": str(standards),
        }),
    )
    assert done.returncode != 0
    assert "Cannot fetch locked Rust dependencies" in done.stderr
    assert not (tmp_path / "scanned").exists()
    assert not (root / "delta.md").exists()


@pytest.mark.parametrize(
    ("reply", "accepted"),
    FrozenList(
        ("success", True),
        ("skipped", False),
        ("unavailable", False),
        ("damaged", False),
        ("missing-base", False),
    ),
)
def test_main_only_reuses_a_successful_trusted_replay(
    tmp_path: Path,
    reply: str,
    *,
    accepted: bool,
) -> None:
    head = "a" * 40
    base = "b" * 40
    report = tmp_path / "output"
    write_executable(
        tmp_path / "gh",
        f"""#!/bin/sh
case "{reply}" in
  unavailable) exit 1 ;;
  damaged) echo 2; exit 0 ;;
esac
case "$2" in
  'repos/o/r/actions/workflows/ci.yml/runs?head_sha={head}&event=pull_request&per_page=100')
    echo '{{"total_count":1,"workflow_runs":[{{
      "id":7,"run_attempt":2,"event":"pull_request","path":".github/workflows/ci.yml",
      "repository":{{"id":1,"full_name":"o/r"}},"head_repository":{{"id":1,"full_name":"o/r"}},
      "head_branch":"candidate","head_sha":"{head}","pull_requests":[],
      "display_title":"PR #12 on main at {base}","status":"completed","conclusion":"success"
    }}]}}' ;;
  'repos/o/r/actions/runs/7/attempts/2/jobs?per_page=100')
    echo '{{"total_count":2,"jobs":[
      {{"name":"checks","run_id":7,"run_attempt":2,"head_sha":"{head}","status":"completed","conclusion":"success"}},
      {{"name":"replay","run_id":7,"run_attempt":2,"head_sha":"{head}","status":"completed","conclusion":"{reply}"}}
    ]}}' ;;
  *) exit 3 ;;
esac
""",
    )
    done = command(
        tmp_path,
        "steps.proven()",
        FrozenOrderedDict.of({
            "GITHUB_OUTPUT": str(report),
            "GITHUB_REPOSITORY": "o/r",
            "GITHUB_SHA": head,
            "PUSH_BASE": "" if reply == "missing-base" else base,
            "PATH": pathsep.join((str(tmp_path), environ.get("PATH", ""))),
        }),
    )
    assert done.returncode == 0, done.stderr
    if accepted:
        assert report.read_text(encoding="utf-8") == "passed=true\n"
    else:
        assert not report.exists()
