import os
import sys
from pathlib import Path
from queue import SimpleQueue
from subprocess import TimeoutExpired
from typing import Annotated, Final, NotRequired, TypedDict
lazy from collections.abc import Callable

from checks.runtime.installed_tools import read_pins
from pydantic import Field
from standards_rust.rules.cargo_commands import PROPTEST_GATE
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.decode import decoded_json, decoded_toml
from std.result import Ok, catching
from std.schema import JsonValue, TomlValue
from tomli_w import dumps
lazy from std.collections import (
    OrderedSequence,
    ReadableMapping,
    ReadableSequence,
)

from sm_tools.ci.core.replay_data import LOCK, PINS, WITNESS
from sm_tools.ci.core.steps import (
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
    missing_checks,
    reproduce,
    stale_caches,
)
from sm_tools.ci.shell.check_output import stream_checks
from sm_tools.ci.shell.replay_data import (
    held_installation,
    installed,
    supplied,
    verified_inputs,
)
from sm_tools.ci.shell.resolved import named_cases
from sm_tools.lane.core.worktree import GH_SECONDS
from sm_tools.shell.decoding import decoded, json_bytes
from sm_tools.shell.io import (
    file_task,
    read_bytes,
    resolved,
    temporary_directory,
    text_output,
)
from sm_tools.shell.process import measured, output, streamed, timed
from sm_tools.shell.tool_pins.cli import standalone_version
from sm_tools.shell.worktree_lock import build_lock
lazy from sm_tools.ci.core.replay_data import Pins


class CacheRecord(TypedDict, extra_items=JsonValue):
    id: int
    key: str
    created_at: Annotated[str, Field(alias="createdAt")]


class UnitRecord(TypedDict, extra_items=JsonValue):
    record: str
    status: str
    language: NotRequired[str]
    check: NotRequired[str]
    errors: NotRequired[FrozenList[str] | None]


def variable(name: str) -> str:
    return os.environ.get(name, "")


def appended(name: str, text: str) -> None:
    file_task(append_text, Path(variable(name)), text)


def append_text(path: Path, text: str) -> None:
    with text_output(path, append=True) as file:
        _ = file.write(text)


def unit_of(line: str) -> Unit | None:
    match decoded_json(line, UnitRecord):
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
    *, token_timeout: float = GH_SECONDS
) -> FrozenOrderedDict[str, str]:
    environment = FrozenOrderedDict.of(os.environ)
    if any(environment.get(name) for name in ("GH_TOKEN", "GITHUB_TOKEN")):
        return environment
    found = catching(OSError, TimeoutExpired, UnicodeError)(timed)(
        "gh", "auth", "token", timeout=token_timeout
    )
    if (
        isinstance(found, Ok)
        and found.value.returncode == 0
        and (token := found.value.stdout.strip())
    ):
        return FrozenOrderedDict.of({**environment, "GH_TOKEN": token})
    return environment


def verified_checks(
    standards: str,
    environment: ReadableMapping[str, str],
    *,
    cwd: Path | None = None,
) -> int | None:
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
    return missing_checks(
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
    command: Callable[[ReadableMapping[str, str]], int],
    *,
    checkout: Path,
    environment: ReadableMapping[str, str],
    pins: Pins,
) -> int:
    clean = FrozenOrderedDict(
        (name, value)
        for name, value in environment.items()
        if name not in CHECK_OVERRIDES
    )

    def run(leased: ReadableMapping[str, str]) -> int:
        return command(
            FrozenOrderedDict.of({
                **leased,
                "SM_LOCK": str(resolved(checkout) / LOCK),
            })
        )

    return supplied(run, pins, environment=clean, verify=True)


def verify(*, pins: Pins = PINS) -> int:
    checkout = Path.cwd()
    with build_lock(checkout):
        return fixture_checks(
            publish_verification,
            checkout=checkout,
            environment=check_environment(),
            pins=pins,
        )


def publish_verification(environment: ReadableMapping[str, str]) -> int:
    missing = verified_checks(variable("STANDARDS"), environment)
    if missing is None:
        _ = sys.stderr.write(f"{VERIFY_ERROR}\n")
        return 2
    appended("GITHUB_OUTPUT", f"missing={missing}\n")
    return 0


def run_checks(
    standards: str,
    environment: ReadableMapping[str, str],
    *,
    cwd: Path | None,
) -> int:
    dashboard = (cwd or Path.cwd()) / "dashboard"
    if dashboard.is_dir() and (
        installed_ui := streamed(
            "npm", "ci", "--ignore-scripts", cwd=dashboard, env=environment
        )
    ):
        return installed_ui
    status = stream_checks(
        checks_command(standards, "run"), cwd=cwd, env=environment
    )
    return status or verified_status(standards, environment, cwd=cwd)


def checks(
    standards: str,
    *,
    cwd: Path | None = None,
    env: ReadableMapping[str, str] | None = None,
    pins: Pins = PINS,
) -> int:
    environment = env if env is not None else check_environment()
    checkout = cwd or Path.cwd()

    def run_leased_checks(leased: ReadableMapping[str, str]) -> int:
        return run_checks(standards, leased, cwd=cwd)

    with build_lock(checkout):
        return fixture_checks(
            run_leased_checks,
            checkout=checkout,
            environment=environment,
            pins=pins,
        )


def verified_status(
    standards: str, environment: ReadableMapping[str, str], *, cwd: Path | None
) -> int:
    missing = verified_checks(standards, environment, cwd=cwd)
    if missing is None:
        _ = sys.stderr.write(f"{VERIFY_ERROR}\n")
        return 2
    return int(missing > 0)


def check_part(standards: str, part: str, *, pins: Pins = PINS) -> int:
    environment = check_environment()
    checkout = Path.cwd()

    def run(leased: ReadableMapping[str, str]) -> int:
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


def fork_checks(
    checkout: Path, standards: str, *, environment: ReadableMapping[str, str]
) -> int:
    config = checkout / "checks.toml"
    document = decoded(
        decoded_toml(read_bytes(config), SourceConfig),
        "checks.toml",
        refusal=SystemExit,
    )
    parts = FrozenList(
        FrozenOrderedDict.of({
            **part,
            "checks": rust_source_checks(part),
        })
        if part.get("language") == "rust"
        else part
        for part in document.get("part")
    )
    _ = file_task(
        config.write_text,
        dumps(FrozenOrderedDict.of({**document, "part": parts})),
        encoding="utf-8",
    )
    clean = FrozenOrderedDict(
        (name, value)
        for name, value in environment.items()
        if name not in FORK_OMISSIONS
    )
    with build_lock(checkout):
        return run_checks(standards, clean, cwd=checkout)


def isolated_checks(
    standards: str, *, source_only: bool = False, pins: Pins = PINS
) -> int:
    with temporary_directory(prefix="sm-checks.") as folder:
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
        environment = FrozenOrderedDict(
            (name, value)
            for name, value in os.environ.items()
            if name not in {"GH_TOKEN", "GITHUB_TOKEN"}
        )
        if source_only:
            return fork_checks(checkout, standards, environment=environment)
        return checks(standards, cwd=checkout, env=environment, pins=pins)


def nextest_ready(
    standards: str, environment: ReadableMapping[str, str]
) -> bool:
    if pin := standalone_version(Path(standards), "NEXTEST"):
        return nextest_matches(pin, environment)
    _ = sys.stderr.write("NEXTEST is missing from the standards' tool pins\n")
    return False


def nextest_matches(pin: str, environment: ReadableMapping[str, str]) -> bool:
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
    standards: str, base: str | None, *, language: str = "rust"
) -> int:
    if isinstance(pins := read_pins(Path(standards)), Ok):
        cwd = "tools" if language == "python" else None
        return streamed(
            *duplication_command(
                standards, pins.value.JSCPD, base=base, language=language
            ),
            cwd=cwd,
        )
    _ = sys.stderr.write("JSCPD is missing from the standards' tool pins\n")
    return 2


def proof_environment(
    destination: Path,
    *,
    environment: ReadableMapping[str, str] = os.environ,
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict((
        *(
            (name, value)
            for name, value in environment.items()
            if name not in PROOF_OVERRIDES
        ),
        ("SM_REPLAY_DATA", str(destination)),
    ))


def nightly_checks(standards: str, base: str, *, destination: Path) -> int:
    def run_nightly_tests(leased: ReadableMapping[str, str]) -> int:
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
        cwd="tools",
    )


def required(standards: str, *, nightly: bool, pins: Pins = PINS) -> int:
    chosen = installed()
    with build_lock(Path.cwd()), held_installation(chosen) as destination:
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


def required_replays(environment: ReadableMapping[str, str]) -> int:
    for arguments in REPLAY:
        if status := streamed(*TOOLS, "run", *arguments, env=environment):
            return status
    return 0


def summary() -> int:
    _ = sys.stdout.write(
        f"{reproduce(variable('GITHUB_SHA'), variable('GITHUB_RUN_ID'))}\n"
    )
    return 0


def api(path: str, *arguments: str) -> bytes:
    response = output(
        "gh", "api", f"repos/{variable('GITHUB_REPOSITORY')}/{path}", *arguments
    )
    response.check_returncode()
    return response.stdout


def current() -> int:
    head = api("git/ref/heads/main", "--jq", ".object.sha")
    if head.decode().strip() == variable("GITHUB_SHA"):
        appended("GITHUB_OUTPUT", "current=true\n")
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


def configured_step(command: str, arguments: ReadableSequence[str]) -> int:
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
            return isolated_checks(standards, source_only=True)
        case "required", []:
            return required(standards, nightly=False)
        case "required", ["--nightly"]:
            return required(standards, nightly=True)
        case _:
            return usage()


def main() -> int:
    match FrozenList(sys.argv[1:]):
        case ["part", "." | "tools" | "dashboard" as part]:
            with measured(f"ci part={part}"):
                return check_part(variable("STANDARDS"), part)
        case ["checks" | "required" as command, *arguments]:
            with measured(f"ci {command}"):
                return configured_step(command, arguments)
        case ["duplication", *bases] if len(bases) <= 1:
            return duplication(
                variable("STANDARDS"), next(iter(bases), "origin/main")
            )
        case ["verify" | "summary" | "current" | "named-cases" as command]:
            return simple_step(command)
        case ["prune-caches", family, key]:
            return prune_caches(family, key)
        case _:
            return usage()


def simple_step(command: object) -> int:
    handlers = FrozenOrderedDict.of({
        "verify": verify,
        "named-cases": named_cases,
        "summary": summary,
        "current": current,
    })
    match command:
        case str():
            handler = handlers.get(command)
            return handler() if handler is not None else usage()
        case _:
            return usage()
