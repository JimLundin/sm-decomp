import hashlib
import re
from dataclasses import dataclass, field
from typing import Literal
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import PurePath

from ordered import FrozenList, FrozenOrderedDict, FrozenOrderedSet

USAGE = """usage: gate

The local source gate. It runs the commands of CI's rules job, and of its rust and python jobs when
the changes tool finds their group changed since the base, committed or in the working tree: the
rules are formatting, the dependency, crate and clean-room rules, the copy and literal checks, doc
links and the README; rust is clippy and the workspace tests; python is the standards' Python
commit tier on the tools and their tests. Beside CI it runs the mechanical review findings of
prereview, and when the branch changes their subject, the planted faults' manifest, the adjusted
vectors' rule owners and each changed domain's adjusted vectors. When the branch changes the crates
the faults patch, the build files or the manifest, it builds the whole selectable fault set
(`check-mutants build`) in place of the manifest validation, naming each fault that doesn't compile.

A pass with nothing uncommitted records its key: the tree, the base's tree, and what the checks
ran with. A later gate of the same key says whose pass it reuses and runs only the review findings,
which read the commit messages the key leaves out.
SM_GATE_FRESH=1 runs the checks anyway.

A failing check prints its name, its exit status or the signal that killed it, and its finding or
the tail of its output. While it runs, the gate's process id is in `git rev-parse --git-path
gate.pid`, so a lane stops its own gate by that id. A stopped gate (SIGTERM, SIGINT or SIGHUP)
kills its checks, names each one it killed and prints GATE STOPPED.

Environment: SM_GATE_BASE (default origin/main; a stacked branch names the branch it builds on),
SM_RUST_BIN (the toolchain's bin), SM_GATE_PASSED (where passes are recorded), STANDARDS (the
standards checkout; by default one at the rev tools/pyproject.toml pins, fetched as CI does)."""

CLEAN = "tools/cleanroom"
CHECK_MUTANTS = "check-mutants"
FAULT_FINDING = r"^(fault \S+ does not compile: |error: |[\w.]+Error: )"
CLEAN_SOURCE = "tools/src/sm_tools/cleanroom"
ADJUSTED_VECTORS_RUN = "adjusted-vectors-run"
ADJUSTED_SOURCES = FrozenList(
    f"{CLEAN_SOURCE}/{layer}/adjusted_vectors_run.py"
    for layer in ("core", "shell")
)
PREREVIEW = "prereview"
PROCESS = "tools/src/sm_tools/shell/process.py"
TOOLS = "tools"
TOOLS_BINARY = "target/debug/tools"
STANDARDS_URL = "https://github.com/JimLundin/standards"
FAULTS = FrozenList((
    "tools/mutants.toml",
    "tools/src/sm_tools/faults",
    PROCESS,
    "tools/pyproject.toml",
    "tools/uv.lock",
    "docs/behaviours",
    "docs/architecture/domains.toml",
    "crates/game/src/production",
    "crates/game/src/production.rs",
    "crates/verify/src/replay/played.rs",
    "scenarios/replay/index.toml",
    "scenarios/replay/baseline.toml",
))
SELECTABLE = FrozenList((
    "tools/mutants.toml",
    "tools/src/sm_tools/faults",
    "crates",
    ":(exclude)crates/app",
    ":(exclude)crates/vector_file",
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    ".cargo",
))
OWNERS = FrozenList((
    f"{CLEAN}/adjusted_rule_owners",
    f"{CLEAN}/adjusted_probe_tests.toml",
    *ADJUSTED_SOURCES,
    "scenarios/vectors",
    "docs/behaviours",
    "crates/clean",
))
DOMAIN_ROOTS = FrozenList(("docs/behaviours", "scenarios/vectors"))
UNINHERITED = FrozenList(("SM_VECTOR_FILE",))
INCLUDE = re.compile(
    r"""^\s*(\[\[)?\s*["']?include["']?\s*(=|\]\])""", re.MULTILINE
)
DOMAIN = re.compile(
    r"^docs/behaviours/([^/.]+)\.md$|^scenarios/vectors/([^/]+)\.toml$"
)
ENVIRONMENT = re.compile(
    r"^(RUST|CARGO|CLEANROOM_|CLIPPY_CONF_DIR$|SM_RUST_BIN$|STANDARDS$)"
)
UNTRUSTED_INDEX = re.compile(r"(?m)^[a-zS]")
TEST_FAILED = re.compile(r"^\s+(FAIL|SIGSEGV|SIGABRT|TIMEOUT) \[")
ORDERED_REV = re.compile(r'^ordered = \{.*\brev = "([0-9a-f]+)"', re.MULTILINE)
MODULE_OK = r"^(?!\S+: \d+ tests ok in |\s+(Compiling|Finished|Blocking) )"
NO_DENY = (
    "DENY SKIPPED: no cargo-deny here; CI's Quality runs cargo deny check bans"
)
CONFIG_NAMES = FrozenList(("config", "config.toml"))
LIMIT = 20
NOT_RUN = 127
TAIL = 5
FOLLOWING_ERROR = 7
FOLLOWING_PANIC = 2
MODULES_SHOWN = 60
type Kept = Literal["log", "head", "last", "after-errors", "test-failures"]


@dataclass(frozen=True, slots=True)
class Matching:
    pattern: str
    limit: int = LIMIT


@dataclass(frozen=True, slots=True)
class Check:
    name: str
    failure: str
    commands: FrozenList[FrozenList[str]]
    kept: Kept | Matching = "log"
    environment: FrozenOrderedDict[str, str] = field(
        default_factory=FrozenOrderedDict[str, str]
    )
    without: FrozenList[str] = field(default_factory=FrozenList[str])


@dataclass(frozen=True, slots=True)
class Ran:
    check: Check
    status: int
    ended: str
    log: FrozenList[str]


@dataclass(frozen=True, slots=True)
class Tools:
    rust: PurePath
    deny: PurePath | None
    python: str
    path: str
    top: PurePath


@dataclass(frozen=True, slots=True)
class Changed:
    rust: bool
    python: bool
    faults: bool
    selectable: bool
    owners: bool
    domains: FrozenList[str]


@dataclass(frozen=True, slots=True)
class RanWith:
    rustc: str
    deny: str | None
    python: str
    version: str
    environment: FrozenOrderedDict[str, str]
    configurations: FrozenList[str]


@dataclass(frozen=True, slots=True)
class Homes:
    home: PurePath
    cargo: PurePath
    xdg: PurePath
    temp: PurePath


def tool_command(python: str, *command: str) -> FrozenList[str]:
    return FrozenList((str(PurePath(python).parent / command[0]), *command[1:]))


def named_domains(paths: Sequence[str]) -> FrozenList[str]:
    named = FrozenOrderedSet(
        next(name for name in match.groups() if name)
        for path in paths
        if (match := DOMAIN.match(path))
    )
    return FrozenList(sorted(named))


def domain_files(name: str) -> FrozenList[str]:
    return FrozenList((
        f"docs/behaviours/{name}.md",
        f"scenarios/vectors/{name}.toml",
    ))


def configurations(top: PurePath, homes: Homes) -> FrozenList[PurePath]:
    home, xdg = homes.home, homes.xdg
    return FrozenList((
        homes.cargo / "config",
        homes.cargo / "config.toml",
        home / "rustfmt.toml",
        home / ".rustfmt.toml",
        xdg / "rustfmt/rustfmt.toml",
        xdg / "rustfmt/.rustfmt.toml",
        *(
            directory / name
            for start in (top, homes.temp)
            for directory in (start, *start.parents)
            for name in (
                ".cargo/config",
                ".cargo/config.toml",
                "rustfmt.toml",
                ".rustfmt.toml",
            )
        ),
    ))


def is_cargo_configuration(path: PurePath) -> bool:
    return path.name in CONFIG_NAMES


def includes_another(text: str) -> bool:
    return bool(INCLUDE.search(text))


def untracked_state(status: str, index: str, others: str) -> bool:
    return bool(status or UNTRUSTED_INDEX.search(index) or others.strip())


def ran_with_digest(ran: RanWith) -> str:
    lines = (
        ran.rustc,
        ran.deny or "no cargo-deny",
        ran.python,
        ran.version,
        *sorted(
            f"{name}={value}"
            for name, value in ran.environment.items()
            if ENVIRONMENT.match(name)
        ),
        *ran.configurations,
    )
    return hashlib.sha256("\n".join(lines).encode()).hexdigest()


def pass_key(tree: str, base_tree: str, ran_with: str) -> str:
    return f"{tree}-{base_tree}-{ran_with}"


def key_tree(key: str) -> str:
    return key.split("-", maxsplit=1)[0]


def check_environment(
    check: Check, environment: Mapping[str, str]
) -> FrozenOrderedDict[str, str]:
    dropped = (*check.without, *UNINHERITED)
    return FrozenOrderedDict(
        (name, value)
        for name, value in (dict(environment) | dict(check.environment)).items()
        if name not in dropped
    )


def after_errors(log: Sequence[str]) -> FrozenList[str]:
    return FrozenList(
        line
        for index, start in enumerate(log)
        if start.startswith("error")
        for line in log[index : index + FOLLOWING_ERROR]
    )[:LIMIT]


def test_failures(log: Sequence[str]) -> FrozenList[str]:
    failed = (line for line in log if TEST_FAILED.match(line))
    panics = (
        line
        for index, start in enumerate(log)
        if "panicked at" in start
        for line in log[index : index + FOLLOWING_PANIC]
    )
    return FrozenList((*failed, *panics, *after_errors(log)))[:LIMIT]


def kept(reason: Kept | Matching, log: Sequence[str]) -> FrozenList[str]:
    match reason:
        case Matching(pattern, limit):
            return FrozenList(line for line in log if re.search(pattern, line))[
                :limit
            ]
        case "head":
            return FrozenList(log[:LIMIT])
        case "last":
            return FrozenList(log[-1:])
        case "after-errors":
            return after_errors(log)
        case "test-failures":
            return test_failures(log)
        case "log":
            return FrozenList(log)


def report(ran: Ran) -> FrozenList[str]:
    output = FrozenList(line for line in ran.log if line.strip())
    shown = FrozenList(
        line for line in kept(ran.check.kept, ran.log) if line.strip()
    )
    status = ran.ended + ("" if output else ", no output")
    return FrozenList((
        f"{ran.check.failure} ({status})",
        *(shown or output[-TAIL:]),
    ))


def stopped(signal: str) -> str:
    return f"GATE STOPPED by {signal}: it killed its running checks"


def prereview_check(base: str, python: str) -> Check:
    return Check(
        PREREVIEW,
        "PREREVIEW FAIL",
        commands(tool_command(python, PREREVIEW, base)),
    )


def commands(*command: Sequence[str]) -> FrozenList[FrozenList[str]]:
    return FrozenList(FrozenList(line) for line in command)


def rules(tools: Tools, base: str) -> FrozenList[Check]:
    cargo = str(tools.rust / "cargo")
    deny = tools.deny
    return FrozenList((
        Check(
            "fmt",
            "FMT FAIL",
            commands((cargo, "fmt", "--all", "--check")),
            Matching(r"^Diff in"),
        ),
        *(
            (
                Check(
                    "deny",
                    "DENY FAIL",
                    commands((str(deny), "--locked", "check", "bans")),
                    "after-errors",
                    environment=FrozenOrderedDict({"PATH": tools.path}),
                ),
            )
            if deny
            else ()
        ),
        Check(
            "crate-rules",
            "CRATE RULES FAIL",
            commands((cargo, "checks", "crate-rules")),
        ),
        Check(
            "copies", "COPIES FAIL", commands((cargo, "checks", "copies", base))
        ),
        Check(
            "literals",
            "LITERALS FAIL",
            commands((cargo, "checks", "literals", base)),
        ),
        Check(
            "clean-room",
            "CLEAN ROOM FAIL",
            commands((cargo, "cleanroom", "check")),
        ),
        Check(
            "doc-links",
            "DOC LINKS FAIL",
            commands((cargo, "checks", "doc-links")),
            "head",
        ),
        Check(
            "readme",
            "README FAIL",
            commands((
                cargo,
                "run",
                "--locked",
                "-q",
                "-p",
                "tools",
                "--bin",
                "tools",
                "--",
                "report",
                "--check",
            )),
            "last",
        ),
    ))


def rust(tools: Tools) -> FrozenList[Check]:
    cargo = str(tools.rust / "cargo")
    return FrozenList((
        Check(
            "clippy",
            "CLIPPY FAIL",
            commands((
                cargo,
                "clippy",
                "--locked",
                "--workspace",
                "--all-targets",
                "--no-deps",
                "--",
                "-D",
                "warnings",
            )),
            Matching(r"^(error|warning)|-->", 10),
            without=FrozenList(("CLIPPY_CONF_DIR",)),
        ),
        Check(
            "nextest",
            "WORKSPACE TESTS FAIL",
            commands((
                cargo,
                "nextest",
                "run",
                "--locked",
                "--workspace",
                "--no-fail-fast",
            )),
            "test-failures",
            environment=FrozenOrderedDict({"PATH": tools.path}),
        ),
    ))


def python(tools: Tools, standards: PurePath) -> FrozenList[Check]:
    cargo = str(tools.rust / "cargo")
    return FrozenList((
        Check(
            "python-standard",
            "PYTHON STANDARD FAIL",
            commands((
                str(standards / "python/check.sh"),
                "commit",
                str(tools.top / TOOLS),
            )),
            environment=FrozenOrderedDict({"PATH": tools.path}),
        ),
        Check(
            "tools-tests",
            "TOOLS TESTS FAIL",
            commands(
                (cargo, "build", "--locked", "-p", "tools", "--bin", "tools"),
                tool_command(tools.python, "run-tests"),
            ),
            Matching(MODULE_OK, MODULES_SHOWN),
            environment=FrozenOrderedDict({
                "PATH": tools.path,
                "CARGO": cargo,
                "SM_TOOLS": str(tools.top / TOOLS_BINARY),
            }),
        ),
    ))


def extra(tools: Tools, changed: Changed) -> FrozenList[Check]:
    checked = "build" if changed.selectable else "validate"
    faults = Check(
        "faults",
        f"FAULTS FAIL: {CHECK_MUTANTS} {checked}",
        commands(tool_command(tools.python, CHECK_MUTANTS, checked)),
        Matching(FAULT_FINDING),
    )
    owners = Check(
        "owners",
        f"OWNERS FAIL: {ADJUSTED_VECTORS_RUN} --owners",
        commands(tool_command(tools.python, ADJUSTED_VECTORS_RUN, "--owners")),
        Matching(r"^adjusted_vectors_run: "),
    )
    adjusted = Check(
        "adjusted",
        f"ADJUSTED FAIL: {ADJUSTED_VECTORS_RUN} --missing",
        commands(
            tool_command(
                tools.python,
                ADJUSTED_VECTORS_RUN,
                "--missing",
                *changed.domains,
            )
        ),
        Matching(r" has no adjusted vector$"),
    )
    return FrozenList(
        check
        for check, wanted in (
            (faults, changed.faults or changed.selectable),
            (owners, changed.owners),
            (adjusted, bool(changed.domains)),
        )
        if wanted
    )


def checks(
    tools: Tools, changed: Changed, base: str, standards: PurePath | None
) -> FrozenList[Check]:
    return FrozenList((
        *rules(tools, base),
        *(rust(tools) if changed.rust else ()),
        *(python(tools, standards) if standards else ()),
        *extra(tools, changed),
    ))


def skipped(changed: Changed) -> FrozenList[str]:
    return FrozenList(
        name
        for name, ran in (
            ("RUST", changed.rust),
            ("PYTHON", changed.python),
            ("FAULTS", changed.faults or changed.selectable),
            ("FAULT BUILD", changed.selectable),
            ("OWNERS", changed.owners),
            ("ADJUSTED", bool(changed.domains)),
        )
        if not ran
    )


def in_order(found: Sequence[Ran], prereview: Ran) -> FrozenList[Ran]:
    after_links = (
        next(
            index
            for index, ran in enumerate(found)
            if ran.check.name == "doc-links"
        )
        + 1
    )
    return FrozenList((*found[:after_links], prereview, *found[after_links:]))


def ran_lines(ran: Ran, *, deny: bool) -> FrozenList[str]:
    return FrozenList((
        *((NO_DENY,) if ran.check.name == "crate-rules" and not deny else ()),
        *(report(ran) if ran.status else ()),
    ))


def results(
    ran: Sequence[Ran], changed: Changed, base: str, *, deny: bool
) -> FrozenList[str]:
    return FrozenList((
        *(line for each in ran for line in ran_lines(each, deny=deny)),
        *(
            f"{name} SKIPPED: no change to its paths since {base}"
            for name in skipped(changed)
        ),
    ))


def standards_rev(pyproject: str) -> str | None:
    found = ORDERED_REV.search(pyproject)
    return found.group(1) if found else None


def no_standards(rev: str | None, place: PurePath) -> str:
    return (
        f"GATE: no standards checkout at {place} for the rev {rev} that"
        " tools/pyproject.toml pins `ordered` to; set STANDARDS to one"
    )


def failed(ran: Sequence[Ran]) -> bool:
    return any(each.status != 0 for each in ran)


def reused(record: str) -> str:
    return (
        f"GATE REUSED: {record.strip()} passed this tree over the same base, "
        "with the same tools"
    )


def unresolved(base: str) -> str:
    return (
        f"GATE: the base {base} is not a commit here; set SM_GATE_BASE to the"
        " one the branch builds on"
    )
