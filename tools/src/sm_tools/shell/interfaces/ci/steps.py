import os
import sys
from functools import partial
from pathlib import Path
from queue import SimpleQueue
from subprocess import CalledProcessError, TimeoutExpired
from typing import Final, Literal, NotRequired, TypedDict
lazy from collections.abc import Callable

from checks.plan.receipts import IMPORTED, RECEIPT
from checks.runtime.installed_tools import read_pins
from checks.runtime.receipts import storage
from standards_rust.rules.cargo_commands import PROPTEST_GATE
from std.codec import Json, JsonValue, TomlValue
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.result import Ok, catching
from std.schema import camel, keyed
from tomli_w import dumps
lazy from std.collections import OrderedMapping, OrderedSequence

from sm_tools.core.ci.proof import CI, SUCCESS, Target
from sm_tools.core.ci.replay_data import LOCK, PINS, WITNESS
from sm_tools.core.ci.steps import (
    GUARDS,
    NIGHTLY_TESTS,
    PROOF_OVERRIDES,
    REPLAY,
    TOOLS,
    USAGE,
    VERIFY_ERROR,
    Cache,
    Unit,
    checks_command,
    duplication_command,
    reproduce,
    stale_caches,
    verification,
)
from sm_tools.core.lane.worktree import GH_SECONDS
from sm_tools.shell.application.ci_proof import qualify
from sm_tools.shell.application.decoding import decoded, json_bytes, toml_bytes
from sm_tools.shell.application.io import (
    current_directory,
    file_task,
    is_file,
    read_bytes,
    resolved,
    temporary_directory,
    text_output,
)
from sm_tools.shell.application.lane.pyproject import standards_revision
from sm_tools.shell.application.process import output, streamed, timed
from sm_tools.shell.interfaces.ci import rust_report
from sm_tools.shell.interfaces.ci.check_output import rust_audit, stream_checks
from sm_tools.shell.interfaces.ci.replay_data import (
    held_installation,
    installed,
    supplied,
    verified_inputs,
)
from sm_tools.shell.interfaces.ci.resolved import named_cases
from sm_tools.shell.interfaces.console import measured
from sm_tools.shell.interfaces.tool_pins.cli import standalone_version
from sm_tools.shell.interfaces.worktree_lock import build_lock
lazy from sm_tools.core.ci.replay_data import Pins
lazy from sm_tools.core.ci.steps import Verification


@keyed(camel)
class CacheRecord(TypedDict, extra_items=JsonValue):
    id: int
    key: str
    created_at: str


class UnitRecord(TypedDict, extra_items=JsonValue):
    record: str
    status: str
    language: NotRequired[str]
    check: NotRequired[str]
    errors: NotRequired[FrozenList[str] | None]


def variable(name: str) -> str:
    return os.environ.get(name, "")


def appended(name: str, text: str) -> None:
    destination = Path(variable(name))
    file_task(append_text, destination, text)


def append_text(path: Path, text: str) -> None:
    with text_output(path, append=True) as file:
        _ = file.write(text)


def unit_of(line: str) -> Unit | None:
    match Json(UnitRecord).parse(line):
        case Ok(unit):
            return Unit(
                record=unit.get("record"),
                status=unit.get("status"),
                language=unit.get("language", ""),
                check=unit.get("check", ""),
                errors=unit.get("errors"),
            )
        case _:
            return None


def check_environment(
    *,
    token_timeout: float = GH_SECONDS,
) -> FrozenOrderedDict[str, str]:
    environment = FrozenOrderedDict.of(os.environ)
    if any(environment.get(name) for name in ("GH_TOKEN", "GITHUB_TOKEN")):
        return environment
    match catching(OSError, TimeoutExpired, UnicodeError)(timed)(
        "gh", "auth", "token", timeout=token_timeout
    ):
        case Ok(result) if result.returncode == 0 and (
            token := result.stdout.strip()
        ):
            return FrozenOrderedDict.of({**environment, "GH_TOKEN": token})
        case _:
            return environment


def verified_checks(
    standards: str,
    environment: OrderedMapping[str, str],
    *,
    cwd: Path | None = None,
) -> Verification | None:
    units = SimpleQueue[Unit | None]()

    def collect(line: str) -> None:
        if line.startswith("{"):
            units.put(unit_of(line))

    status = stream_checks(
        checks_command(standards, "verify"),
        cwd=cwd,
        env=environment,
        on_line=collect,
    )
    return verification(
        FrozenList(units.get_nowait() for _ in range(units.qsize())),
        status=status,
    )


CHECK_OVERRIDES: Final = FrozenList((
    "SM_BUNDLE",
    "SM_ROM_KEY",
    "SM_REPLAY_CASE",
    "SM_SEARCH_EXPECT_FAULT",
    "SM_FRAME_HUD_WRAM",
    "SM_LSNES",
    "SM_LSNES_KEEP",
    "SM_PLAYED",
    "SM_PLAYED_END",
    "SM_VECTOR_FILE",
))


FORK_OMISSIONS: Final = FrozenOrderedSet((
    *CHECK_OVERRIDES,
    *WITNESS,
    "SM_REPLAY_DATA",
    "SM_LOCK",
))


def fixture_checks(
    command: Callable[[OrderedMapping[str, str]], int],
    *,
    checkout: Path,
    environment: OrderedMapping[str, str],
    pins: Pins,
) -> int:
    clean = FrozenOrderedDict(
        (name, value)
        for name, value in environment.items()
        if name not in CHECK_OVERRIDES
    )

    def run(leased: OrderedMapping[str, str]) -> int:
        return command(
            FrozenOrderedDict.of({
                **leased,
                "SM_LOCK": str(resolved(checkout) / LOCK),
            })
        )

    return supplied(run, pins, environment=clean, verify=True)


def verify(
    *,
    pins: Pins = PINS,
    mode: Literal["verify", "plan"] = "verify",
) -> int:
    checkout = current_directory()
    with build_lock(checkout):
        return fixture_checks(
            partial(publish_verification, mode=mode),
            checkout=checkout,
            environment=check_environment(),
            pins=pins,
        )


def publish_verification(
    environment: OrderedMapping[str, str],
    *,
    mode: Literal["verify", "plan"] = "verify",
) -> int:
    if mode == "plan" and fresh_rust_tests(current_directory(), environment):
        appended("GITHUB_OUTPUT", "run_checks=true\nrust_tests=true\n")
        return 0
    result = verified_checks(variable("STANDARDS"), environment)
    if result is None:
        _ = sys.stderr.write(f"{VERIFY_ERROR}\n")
        return 2
    build = "true" if result.rust_tests else "false"
    decision = (
        f"run_checks={str(result.missing > 0).lower()}"
        if mode == "plan"
        else f"missing={result.missing}"
    )
    appended("GITHUB_OUTPUT", f"{decision}\nrust_tests={build}\n")
    return 0


def build_tests(
    *,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
) -> int:
    with build_lock(cwd or current_directory()), measured("ci build-tests"):
        return streamed(
            "cargo",
            "nextest",
            "run",
            "--workspace",
            "--locked",
            "--no-run",
            cwd=cwd,
            env=env,
        )


def run_checks(
    standards: str,
    environment: OrderedMapping[str, str],
    *,
    cwd: Path | None,
) -> int:
    dashboard = (cwd or current_directory()) / "dashboard"
    if dashboard.is_dir():
        with measured("ci dashboard-dependencies"):
            if installed_ui := streamed(
                "npm", "ci", "--ignore-scripts", cwd=dashboard, env=environment
            ):
                return installed_ui
    with measured("ci checks-run"):
        status = stream_checks(
            checks_command(standards, "run"),
            cwd=cwd,
            env=environment,
            measure=environment.get("GITHUB_ACTIONS") == "true",
        )
    if status != 0:
        return status
    with measured("ci checks-verify"):
        return verified_status(standards, environment, cwd=cwd)


def checks(
    standards: str,
    *,
    cwd: Path | None = None,
    env: OrderedMapping[str, str] | None = None,
    pins: Pins = PINS,
) -> int:
    environment = env if env is not None else check_environment()
    checkout = cwd or current_directory()

    def run_leased_checks(leased: OrderedMapping[str, str]) -> int:
        return run_checks(standards, leased, cwd=cwd)

    with build_lock(checkout):
        return fixture_checks(
            run_leased_checks,
            checkout=checkout,
            environment=environment,
            pins=pins,
        )


def verified_status(
    standards: str,
    environment: OrderedMapping[str, str],
    *,
    cwd: Path | None,
) -> int:
    result = verified_checks(standards, environment, cwd=cwd)
    if result is None:
        _ = sys.stderr.write(f"{VERIFY_ERROR}\n")
        return 2
    return int(result.missing > 0)


def check_part(standards: str, part: str, *, pins: Pins = PINS) -> int:
    environment = check_environment()
    checkout = current_directory()

    def run(leased: OrderedMapping[str, str]) -> int:
        return stream_checks(checks_command(standards, "run", part), env=leased)

    with build_lock(checkout):
        if part == ".":
            return fixture_checks(
                run,
                checkout=checkout,
                environment=environment,
                pins=pins,
            )
        return run(environment)


class SourcePart(TypedDict, extra_items=TomlValue):
    language: str
    checks: NotRequired[FrozenList[str]]


class SourceConfig(TypedDict, extra_items=TomlValue):
    part: FrozenList[SourcePart]


LOCAL_RUST_TESTS: Final = "bf2e9472f986af1116d9d1a82c39b8b13fc7d137"


def fresh_rust_tests(
    checkout: Path,
    environment: OrderedMapping[str, str],
) -> bool:
    if (
        environment.get("GITHUB_EVENT_NAME") != "pull_request"
        or environment.get("GITHUB_RUN_ATTEMPT") != "1"
        or environment.get("RUNNER_ENVIRONMENT") != "github-hosted"
        or IMPORTED in environment
        or environment.get("STANDARDS_TRIAL_PROFILES")
    ):
        return False
    folder = storage(checkout)
    if folder is None or is_file(folder / RECEIPT):
        return False
    if standards_revision(checkout / "pyproject.toml") != LOCAL_RUST_TESTS:
        return False
    document = source_config(checkout / "checks.toml")
    return any(
        part.get("language") == "rust" and "test" in part.get("checks", ())
        for part in document.get("part")
    )


def rust_source_checks(part: SourcePart) -> FrozenList[str]:
    selected = FrozenList(
        check for check in part.get("checks", ()) if check != "test"
    )
    if not selected:
        message = (
            "checks.toml: source-only Rust needs explicit checks beyond test"
        )
        raise SystemExit(message)
    return selected


def source_config(config: Path) -> SourceConfig:
    contents = read_bytes(config)
    return decoded(
        toml_bytes(contents, schema=SourceConfig),
        "checks.toml",
        refusal=SystemExit,
    )


def configure_source(
    checkout: Path,
    *,
    mode: Literal["fork", "rust-audit"],
) -> None:
    config = checkout / "checks.toml"
    document = source_config(config)
    parts = FrozenList(
        FrozenOrderedDict.of({
            **part,
            "checks": FrozenList(("rules",))
            if mode == "rust-audit"
            else rust_source_checks(part),
        })
        if part.get("language") == "rust"
        else part
        for part in document.get("part")
    )
    text = dumps(FrozenOrderedDict.of({**document, "part": parts}))
    _ = file_task(
        config.write_text,
        text,
        encoding="utf-8",
    )


def fetch_locked(
    checkout: Path,
    *,
    environment: OrderedMapping[str, str],
) -> None:
    # Rust rules query offline metadata for every target, even on a Linux build.
    if streamed("cargo", "fetch", "--locked", cwd=checkout, env=environment):
        revision = rust_report.commit("HEAD", cwd=checkout)
        message = f"Cannot fetch locked Rust dependencies for {revision}"
        raise SystemExit(message)


def source_checks(
    checkout: Path,
    standards: str,
    *,
    mode: Literal["fork", "rust-audit"],
    environment: OrderedMapping[str, str],
) -> int:
    with build_lock(checkout):
        configure_source(checkout, mode=mode)
        if mode == "rust-audit":
            return rust_audit(
                checks_command(standards, "run", "--static", "."),
                cwd=checkout,
                env=environment,
            )
        return run_checks(standards, environment, cwd=checkout)


def isolated_environment() -> OrderedMapping[str, str]:
    return FrozenOrderedDict(
        (name, value)
        for name, value in os.environ.items()
        if name
        not in {
            "GH_TOKEN",
            "GITHUB_TOKEN",
            "UV_PROJECT_ENVIRONMENT",
            "VIRTUAL_ENV",
        }
    )


def prepare_checkout(folder: Path, revision: str) -> Path:
    origin = folder / "notes.git"
    checkout = folder / "checkout"
    _ = streamed("git", "init", "-q", "--bare", str(origin), check=True)
    _ = streamed(
        "git",
        "clone",
        "-q",
        "--shared",
        "--no-tags",
        ".",
        str(checkout),
        check=True,
    )
    _ = streamed(
        "git",
        "remote",
        "set-url",
        "origin",
        str(origin),
        cwd=checkout,
        check=True,
    )
    _ = streamed(
        "git", "checkout", "-q", "--detach", revision, cwd=checkout, check=True
    )
    return checkout


def sync_checkout(checkout: Path, clean: OrderedMapping[str, str]) -> int:
    return streamed(
        "uv",
        "sync",
        "--locked",
        "--all-packages",
        "--all-groups",
        "--quiet",
        cwd=checkout,
        env=clean,
    )


AUDIT_ENVIRONMENT: Final = FrozenOrderedSet((
    "HOME",
    "PATH",
    "LANG",
    "LC_ALL",
    "TMPDIR",
    "UV_CACHE_DIR",
    "RUSTUP_HOME",
    "CARGO_HOME",
))


def snapshot(standards: str, revision: str) -> rust_report.Snapshot:
    with temporary_directory(prefix="sm-rust.") as folder:
        checkout = prepare_checkout(folder, revision)
        clean = FrozenOrderedDict(
            (name, value)
            for name, value in os.environ.items()
            if name in AUDIT_ENVIRONMENT
        )
        if sync_checkout(checkout, clean):
            message = "Cannot install the locked Rust audit tools"
            raise SystemExit(message)
        fetch_locked(checkout, environment=clean)
        configure_source(checkout, mode="rust-audit")
        return rust_report.scan_snapshot(
            checkout, standards=standards, environment=clean
        )


def isolated_checks(
    standards: str,
    *,
    mode: Literal["trusted", "fork", "rust-audit"] = "trusted",
    pins: Pins = PINS,
) -> int:
    with temporary_directory(prefix="sm-checks.") as folder:
        checkout = prepare_checkout(folder, "HEAD")
        environment = isolated_environment()
        clean = FrozenOrderedDict(
            (name, value)
            for name, value in environment.items()
            if name not in FORK_OMISSIONS
        )
        if status := sync_checkout(checkout, clean):
            return status
        fetch_locked(checkout, environment=clean)
        if mode != "trusted":
            return source_checks(
                checkout, standards, mode=mode, environment=clean
            )
        if status := build_tests(cwd=checkout, env=clean):
            return status
        return checks(standards, cwd=checkout, env=environment, pins=pins)


def nextest_ready(
    standards: str,
    environment: OrderedMapping[str, str],
) -> bool:
    if pin := standalone_version(Path(standards), "NEXTEST"):
        return nextest_matches(pin, environment)
    _ = sys.stderr.write("NEXTEST is missing from the standards' tool pins\n")
    return False


def nextest_matches(pin: str, environment: OrderedMapping[str, str]) -> bool:
    found = output("cargo", "nextest", "--version", env=environment)
    match found.stdout.decode(errors="replace").split():
        case ["cargo-nextest", version, *_] if (
            found.returncode == 0 and version == pin
        ):
            return True
        case _:
            _ = sys.stderr.write(
                f"install cargo-nextest {pin} before running the required checks\n"
            )
            return False


def duplication(
    standards: str,
    base: str | None,
    *,
    language: str = "rust",
) -> int:
    match read_pins(Path(standards)):
        case Ok(pins):
            cwd = Path("tools") if language == "python" else None
            command = duplication_command(
                standards, pins.JSCPD, base=base, language=language
            )
            return streamed(*command, cwd=cwd)
        case _:
            _ = sys.stderr.write(
                "JSCPD is missing from the standards' tool pins\n"
            )
            return 2


def proof_environment(
    destination: Path,
    *,
    environment: OrderedMapping[str, str] | None = None,
) -> FrozenOrderedDict[str, str]:
    inherited = (
        environment
        if environment is not None
        else FrozenOrderedDict.of(os.environ)
    )
    return FrozenOrderedDict((
        *(
            (name, value)
            for name, value in inherited.items()
            if name not in PROOF_OVERRIDES
        ),
        ("SM_REPLAY_DATA", str(destination)),
    ))


def nightly_checks(standards: str, base: str, *, destination: Path) -> int:
    def run_nightly_tests(leased: OrderedMapping[str, str]) -> int:
        return streamed(
            *NIGHTLY_TESTS,
            env=FrozenOrderedDict.of({
                **proof_environment(destination, environment=leased),
                **PROPTEST_GATE,
            }),
        )

    status = supplied(run_nightly_tests, destination=destination)
    return (
        status
        or duplication(standards, base)
        or duplication(standards, None, language="python")
        or stream_checks(
            checks_command(standards, "mutate", "tools"),
            env=check_environment(),
        )
        or count_python()
    )


def count_python() -> int:
    return streamed(
        "scc",
        "--exclude-dir",
        ".git,mutants,mutants.out,mutants.out.old,.stryker-tmp",
        "--include-ext",
        "py,pyw",
        "--no-cocomo",
        ".",
        cwd=Path("tools"),
    )


def required(standards: str, *, nightly: bool, pins: Pins = PINS) -> int:
    chosen = installed()
    with (
        build_lock(current_directory()),
        held_installation(chosen) as destination,
    ):
        if destination is None:
            _ = sys.stderr.write(
                f"replay data at {chosen} has no installation folder\n"
            )
            return 3
        if refusal := verified_inputs(destination, pins, install=chosen):
            _ = sys.stderr.write(f"{refusal}\n")
            return 3
        return required_checks(
            standards, nightly=nightly, destination=destination
        )


def required_checks(standards: str, *, nightly: bool, destination: Path) -> int:
    environment = proof_environment(destination)
    if not nextest_ready(standards, environment):
        return 2
    base = variable("DUPLICATION_BASE") or "origin/main"
    for name in GUARDS:
        if status := streamed(*TOOLS, name, "origin/main"):
            return status
    played = (
        streamed(*TOOLS, "run", "played", env=environment) if nightly else 0
    )
    if status := required_replays(environment):
        return status
    status = (
        nightly_checks(standards, base, destination=destination)
        if nightly
        else 0
    )
    return played or status


def required_replays(environment: OrderedMapping[str, str]) -> int:
    for arguments in REPLAY:
        if status := streamed(*TOOLS, "run", *arguments, env=environment):
            return status
    return 0


def summary() -> int:
    _ = sys.stdout.write(
        f"{reproduce(variable('GITHUB_SHA'), variable('GITHUB_RUN_ID'))}\n"
    )
    return 0


def api(api_path: str, *arguments: str) -> bytes:
    response = output(
        "gh",
        "api",
        f"repos/{variable('GITHUB_REPOSITORY')}/{api_path}",
        *arguments,
    )
    response.check_returncode()
    return response.stdout


def current() -> int:
    head = api("git/ref/heads/main", "--jq", ".object.sha")
    if head.decode().strip() == variable("GITHUB_SHA"):
        appended("GITHUB_OUTPUT", "current=true\n")
    return 0


def proven() -> int:
    target = Target(
        repository=variable("GITHUB_REPOSITORY"),
        head=variable("GITHUB_SHA"),
        base=variable("PUSH_BASE"),
    )
    match catching(CalledProcessError, OSError)(qualify)(
        api, target=target, workflow=CI
    ):
        case Ok(value=value) if value == SUCCESS:
            appended("GITHUB_OUTPUT", "passed=true\n")
        case _:
            pass
    return 0


def caches(listing: bytes) -> OrderedSequence[Cache]:
    listed = json_bytes(listing, FrozenList[CacheRecord])
    entries = decoded(listed, "ci-steps: the cache listing", refusal=SystemExit)
    return FrozenList(
        Cache(
            id=found.get("id"),
            key=found.get("key"),
            created_at=found.get("created_at"),
        )
        for found in entries
    )


def prune_caches(family: str, key: str) -> int:
    listing = output(
        "gh",
        "cache",
        "list",
        "--ref",
        "refs/heads/main",
        "--key",
        family,
        "--limit",
        "100",
        "--json",
        "id,key,createdAt",
        check=True,
    )
    for stale in stale_caches(caches(listing.stdout), key):
        _ = output("gh", "cache", "delete", str(stale), check=True)
    return 0


def usage() -> int:
    _ = sys.stderr.write(f"{USAGE}\n")
    return 2


def configured_step(command: str, arguments: OrderedSequence[str]) -> int:
    match FrozenList(arguments):
        case [first, *rest] if not first.startswith("--"):
            standards, flags = first, rest
        case _:
            standards, flags = variable("STANDARDS"), arguments
    match command, flags:
        case "checks", []:
            return checks(standards)
        case "checks", ["--isolated"]:
            return isolated_checks(standards)
        case "checks", ["--isolated", "--source-only"]:
            return isolated_checks(standards, mode="fork")
        case "required", []:
            return required(standards, nightly=False)
        case "required", ["--nightly"]:
            return required(standards, nightly=True)
        case _:
            return usage()


def audit() -> int:
    return isolated_checks(variable("STANDARDS"), mode="rust-audit")


def report_step(arguments: OrderedSequence[str]) -> int:
    match FrozenList(arguments):
        case ["rust-compare", base, report]:
            return rust_report.compare_revisions(
                base,
                report=Path(report),
                standards=variable("STANDARDS"),
                scan=snapshot,
            )
        case ["duplication", *bases] if len(bases) <= 1:
            base = next(iter(bases), "origin/main")
            return duplication(variable("STANDARDS"), base)
        case _:
            return usage()


def main() -> int:
    match FrozenList(sys.argv[1:]):
        case ["part", "." | "tools" | "dashboard" as part]:
            with measured(f"ci part={part}"):
                return check_part(variable("STANDARDS"), part)
        case ["checks" | "required" as command, *arguments]:
            with measured(f"ci {command}"):
                return configured_step(command, FrozenList(arguments))
        case ["duplication" | "rust-compare", *_] as arguments:
            return report_step(arguments)
        case [
            "verify"
            | "plan"
            | "build-tests"
            | "summary"
            | "current"
            | "proven"
            | "named-cases"
            | "rust-audit" as command
        ]:
            return simple_step(command)
        case ["prune-caches", family, key]:
            return prune_caches(family, key)
        case _:
            return usage()


def simple_step(command: object) -> int:
    handlers = FrozenOrderedDict.of({
        "verify": verify,
        "plan": partial(verify, mode="plan"),
        "build-tests": build_tests,
        "rust-audit": audit,
        "named-cases": named_cases,
        "summary": summary,
        "current": current,
        "proven": proven,
    })
    match command:
        case str():
            handler = handlers.get(command)
            return handler() if handler is not None else usage()
        case _:
            return usage()
