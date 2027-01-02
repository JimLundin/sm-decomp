import sys
from pathlib import Path
from random import SystemRandom
from typing import Final

from std.collections import FrozenList, OrderedSequence
from std.result import Err, catching

from sm_tools.core.cleanroom.confine import Role
from sm_tools.core.cleanroom.lexicon import Lexicon, Plain, lines
from sm_tools.core.cleanroom.scan import Finding, report, scan
from sm_tools.core.repository.behaviours import RESEARCH
from sm_tools.core.repository.rust import typed_tokens
from sm_tools.shell.application.cleanroom.rules import (
    LEXICON,
    check,
    files,
    load_lexicon,
    load_policy,
    read,
    scan_path,
)
from sm_tools.shell.application.io import file_task, matching_files
from sm_tools.shell.interfaces.cleanroom.launch import (
    Lane,
    Options,
    Provider,
    launch,
)

SALT_BYTES: Final = 8
USAGE: Final = (
    "usage: cleanroom launch implementer|reviewer BRANCH PATH BASE BRIEF\n"
    "       cleanroom launch --provider claude|codex implementer|reviewer BRANCH PATH BASE BRIEF [--write-crate crates/clean/NAME]... [--run]\n"
    "       cleanroom lexicon LOGS_DIR... -- ROUTES\n"
    "       cleanroom check [ROOT]\n"
    "       cleanroom scan [--lexicon DIR] PATH..."
)


def add_routes(plain: Plain, routes: str) -> None:
    plain.routed(FrozenList.of(line.lower() for line in lines(routes) if line))


def bank_logs(plain: Plain, logs: OrderedSequence[str]) -> None:
    for directory in logs:
        folder = Path(directory)
        for log in sorted(files(folder)):
            if log.suffix == ".txt":
                plain.bank_log(read(log))


def observe_sources(plain: Plain) -> None:
    verify = Path("crates/verify/src")
    for source in sorted(files(verify)):
        if source.suffix != ".rs":
            continue
        tokens = typed_tokens(read(source))
        plain.observer_rust(FrozenList.of(token.text for token in tokens))


def build_lexicon(logs: OrderedSequence[str], *, routes: str, salt: str) -> str:
    plain = Plain()
    bank_logs(plain, logs)
    observe_sources(plain)
    notes = matching_files(Path(RESEARCH), "*/*.decode.md")
    for path in sorted(notes):
        plain.decode_notes(read(path))
    add_routes(plain, routes)
    outputs, summary = plain.contents(salt)
    LEXICON.mkdir(parents=True, exist_ok=True)
    for name, body in outputs.items():
        _ = (LEXICON / name).write_text(body, encoding="utf-8")
    return summary


def run_check(root: Path) -> tuple[str, bool]:
    policy = load_policy(Path())
    found = file_task(check, root, policy)
    listed = "".join(f"{finding.text()}\n" for finding in found)
    return f"{listed}rules: {len(found)} findings\n", bool(found)


def scanned_file(vocabulary: Lexicon, path: Path) -> FrozenList[Finding]:
    return FrozenList.of(scan_path(vocabulary, path))


def run_scan(
    lexicon: Path,
    arguments: OrderedSequence[str],
) -> tuple[str, bool]:
    vocabulary = file_task(load_lexicon, lexicon)
    found = FrozenList.of(
        finding
        for source in arguments
        for finding in (
            scan(
                vocabulary,
                source_name="-",
                src=sys.stdin.buffer.read().decode("utf-8"),
            )
            if source == "-"
            else file_task(scanned_file, vocabulary, Path(source))
        )
    )
    return report(found), bool(found)


def write_crates(flags: OrderedSequence[str]) -> FrozenList[str]:
    if len(flags) % 2 or any(flag != "--write-crate" for flag in flags[::2]):
        raise ValueError(USAGE)
    return FrozenList.of(flags[1::2])


def run_launch(args: OrderedSequence[str]) -> tuple[str, bool]:
    match args:
        case ["--provider", provider, role, branch, path, base, brief, *flags]:
            match flags:
                case [*scope, "--run"]:
                    execute = True
                case scope:
                    execute = False
            selected = FrozenList.of(scope)
            crates = write_crates(selected)
            return launch(
                Lane(
                    role=Role(role),
                    branch=branch,
                    worktree=Path(path),
                    base=base,
                    brief=Path(brief),
                ),
                options=Options(
                    provider=Provider(provider),
                    crates=crates,
                    execute=execute,
                ),
            )
        case [role, branch, path, base, brief]:
            return launch(
                Lane(
                    role=Role(role),
                    branch=branch,
                    worktree=Path(path),
                    base=base,
                    brief=Path(brief),
                )
            )
        case _:
            raise ValueError(USAGE)


def run(
    args: OrderedSequence[str],
    *,
    salt: str | None = None,
) -> tuple[str, bool]:
    match args:
        case ["launch", *arguments]:
            return run_launch(FrozenList.of(arguments))
        case ["check"]:
            return run_check(Path())
        case ["check", root] if not root.startswith("--"):
            return run_check(Path(root))
        case ["scan", "--lexicon", lexicon, *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(Path(lexicon), FrozenList.of(paths))
        case ["scan", *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(LEXICON, FrozenList.of(paths))
        case ["lexicon", *logs, "--", routes] if "--" not in logs:
            return file_task(
                build_lexicon,
                FrozenList.of(logs),
                routes=sys.stdin.buffer.read().decode("utf-8")
                if routes == "-"
                else file_task(read, Path(routes)),
                salt=salt or SystemRandom().randbytes(SALT_BYTES).hex(),
            ), False
        case _:
            raise ValueError(USAGE)


def main() -> int:
    args = FrozenList.of(sys.argv[1:])
    if args in {("--help",), ("-h",)}:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    match found := catching(OSError, ValueError)(run)(args):
        case Err():
            _ = sys.stderr.write(f"{found.error}\n")
            return 2
        case _:
            output, failed = found.value
    _ = sys.stdout.write(output)
    return int(failed)
