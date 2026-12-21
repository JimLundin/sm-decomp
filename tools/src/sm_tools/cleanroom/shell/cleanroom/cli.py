import sys
from pathlib import Path
from random import SystemRandom
from typing import Final

from std.collections import FrozenList, ReadableSequence
from std.result import Err, catching

from sm_tools.cleanroom.core.confine import Role
from sm_tools.cleanroom.core.lexicon import Plain, lines
from sm_tools.cleanroom.core.scan import report, scan
from sm_tools.cleanroom.shell.launch import launch
from sm_tools.cleanroom.shell.rules import (
    LEXICON,
    check,
    files,
    load_lexicon,
    load_policy,
    read,
    scan_path,
)
from sm_tools.repository.core.behaviours import RESEARCH
from sm_tools.repository.core.rust import typed_tokens
from sm_tools.shell.io import file_task

SALT_BYTES: Final = 8
USAGE: Final = (
    "usage: cleanroom launch implementer|reviewer BRANCH PATH BASE BRIEF\n"
    "       cleanroom lexicon LOGS_DIR... -- ROUTES\n"
    "       cleanroom check [ROOT]\n"
    "       cleanroom scan [--lexicon DIR] PATH..."
)


def add_routes(plain: Plain, routes: str) -> None:
    plain.routed(FrozenList(line.lower() for line in lines(routes) if line))


def bank_logs(plain: Plain, logs: ReadableSequence[str]) -> None:
    for directory in logs:
        for log in sorted(files(Path(directory))):
            if log.suffix == ".txt":
                plain.bank_log(read(log))


def observe_sources(plain: Plain) -> None:
    for source in sorted(files(Path("crates/verify/src"))):
        if source.suffix != ".rs":
            continue
        tokens = typed_tokens(read(source))
        plain.observer_rust(FrozenList(token.text for token in tokens))


def build_lexicon(
    logs: ReadableSequence[str], *, routes: str, salt: str
) -> str:
    plain = Plain()
    bank_logs(plain, logs)
    observe_sources(plain)
    for path in sorted(Path(RESEARCH).glob("*/*.decode.md")):
        plain.decode_notes(read(path))
    add_routes(plain, routes)
    outputs, summary = plain.contents(salt)
    LEXICON.mkdir(parents=True, exist_ok=True)
    for name, body in outputs.items():
        _ = (LEXICON / name).write_text(body, encoding="utf-8")
    return summary


def run_check(root: Path) -> tuple[str, bool]:
    found = file_task(check, root, load_policy(Path()))
    listed = "".join(f"{finding.text()}\n" for finding in found)
    return f"{listed}rules: {len(found)} findings\n", bool(found)


def run_scan(lexicon: Path, paths: ReadableSequence[str]) -> tuple[str, bool]:
    vocabulary = file_task(load_lexicon, lexicon)
    found = FrozenList(
        finding
        for path in paths
        for finding in (
            scan(
                vocabulary,
                path="-",
                src=sys.stdin.buffer.read().decode("utf-8"),
            )
            if path == "-"
            else file_task(FrozenList, scan_path(vocabulary, Path(path)))
        )
    )
    return report(found), bool(found)


def run(
    args: ReadableSequence[str], *, salt: str | None = None
) -> tuple[str, bool]:
    match args:
        case ["launch", role, branch, path, base, brief]:
            return launch(
                Role(role),
                branch,
                worktree=Path(path),
                base=base,
                brief=Path(brief),
            )
        case ["check"]:
            return run_check(Path())
        case ["check", root] if not root.startswith("--"):
            return run_check(Path(root))
        case ["scan", "--lexicon", lexicon, *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(Path(lexicon), paths)
        case ["scan", *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(LEXICON, paths)
        case ["lexicon", *logs, "--", routes] if "--" not in logs:
            return file_task(
                build_lexicon,
                logs,
                routes=sys.stdin.buffer.read().decode("utf-8")
                if routes == "-"
                else file_task(read, Path(routes)),
                salt=salt or SystemRandom().randbytes(SALT_BYTES).hex(),
            ), False
        case _:
            raise ValueError(USAGE)


def main() -> int:
    args = FrozenList(sys.argv[1:])
    if args in {("--help",), ("-h",)}:
        _ = sys.stdout.write(f"{USAGE}\n")
        return 0
    found = catching(OSError, ValueError)(run)(args)
    if isinstance(found, Err):
        _ = sys.stderr.write(f"{found.error}\n")
        return 2
    output, failed = found.value
    _ = sys.stdout.write(output)
    return int(failed)
