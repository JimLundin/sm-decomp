import sys
from pathlib import Path
from random import SystemRandom
from typing import Final
lazy from collections.abc import Sequence

import msgspec
from std.collections import FrozenList

import sm_tools.cleanroom.shell.run
from sm_tools.cleanroom.core.export import export_args
from sm_tools.cleanroom.core.lexicon import Plain, lines
from sm_tools.cleanroom.core.scan import report, scan
from sm_tools.cleanroom.shell import importing
from sm_tools.cleanroom.shell.export import write
from sm_tools.cleanroom.shell.launch import launch
from sm_tools.cleanroom.shell.rules import (
    LEXICON,
    UnreadableError,
    check,
    files,
    load_lexicon,
    load_policy,
    scan_path,
)
from sm_tools.cleanroom.shell.run import names, probe
from sm_tools.repository.core.rust import typed_tokens

SALT_BYTES: Final = 8
USAGE: Final = (
    "usage: cleanroom export [--commit COMMIT] [--review] DOMAIN BRIEF\n"
    "       cleanroom launch [--commit COMMIT] [--review] DOMAIN BRIEF\n"
    "       cleanroom run NAME [BRIEF]\n"
    "       cleanroom run --probe NAME\n"
    "       cleanroom import NAME\n"
    "       cleanroom lexicon LOGS_DIR... -- ROUTES\n"
    "       cleanroom check [ROOT]\n"
    "       cleanroom scan [--lexicon DIR] PATH..."
)


def read(path: Path) -> str:
    return (
        sys.stdin.buffer.read() if path == Path("-") else path.read_bytes()
    ).decode("utf-8")


def add_routes(plain: Plain, *, routes: str) -> None:
    plain.routed(FrozenList(line.lower() for line in lines(routes) if line))


def bank_logs(plain: Plain, *, logs: Sequence[str]) -> None:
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


def build_lexicon(logs: Sequence[str], *, routes: Path, salt: str) -> str:
    plain = Plain()
    bank_logs(plain, logs=logs)
    observe_sources(plain)
    for path in sorted(Path("docs/behaviours").glob("*.decode.md")):
        plain.decode_notes(read(path))
    add_routes(plain, routes=read(routes))
    outputs, summary = plain.contents(salt)
    LEXICON.mkdir(parents=True, exist_ok=True)
    for name, body in outputs.items():
        _ = (LEXICON / name).write_text(body, encoding="utf-8")
    return summary


def run_check(root: Path) -> tuple[str, bool]:
    found = check(root, policy=load_policy(Path()))
    listed = "".join(f"{finding.text()}\n" for finding in found)
    return f"{listed}rules: {len(found)} findings\n", bool(found)


def run_scan(lexicon: Path, *, paths: Sequence[str]) -> tuple[str, bool]:
    vocabulary = load_lexicon(lexicon)
    found = FrozenList(
        finding
        for path in paths
        for finding in (
            scan(vocabulary, path="-", src=read(Path(path)))
            if path == "-"
            else scan_path(vocabulary, path=Path(path))
        )
    )
    return report(found), bool(found)


def run_export(args: Sequence[str]) -> tuple[str, bool]:
    export, brief = parsed(export_args(args))
    return write(export, brief=Path(brief)), False


def run_launch(args: Sequence[str]) -> tuple[str, bool]:
    export, brief = parsed(export_args(args))
    return launch(export, brief=Path(brief))


def parsed[Value](found: Value | None) -> Value:
    if found is None:
        raise ValueError(USAGE)
    return found


def run_lane(args: Sequence[str]) -> tuple[str, bool]:
    match FrozenList(args):
        case ["--probe", name]:
            return probe(name)
        case [name, *brief] if len(brief) <= 1 and not name.startswith("--"):
            return sm_tools.cleanroom.shell.run.run(
                name, brief=next((Path(b) for b in brief), None)
            )
        case _:
            raise ValueError(USAGE)


def session(args: Sequence[str]) -> tuple[str, bool]:
    match FrozenList(args):
        case ["export", *rest]:
            return run_export(rest)
        case ["launch", *rest]:
            return run_launch(rest)
        case ["run", *rest]:
            return run_lane(rest)
        case ["import", name]:
            return importing.run(name)
        case ["--relay-names", lane]:
            return names(
                sys.stdin.buffer.read(), trusted=Path(), lane=Path(lane)
            )
        case _:
            raise ValueError(USAGE)


def run(args: Sequence[str], *, salt: str | None = None) -> tuple[str, bool]:
    match FrozenList(args):
        case ["export" | "launch" | "run" | "import" | "--relay-names", *_]:
            return session(args)
        case ["check"]:
            return run_check(Path())
        case ["check", root] if not root.startswith("--"):
            return run_check(Path(root))
        case ["scan", "--lexicon", lexicon, *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(Path(lexicon), paths=paths)
        case ["scan", *paths] if paths and not any(
            path.startswith("--") for path in paths
        ):
            return run_scan(LEXICON, paths=paths)
        case ["lexicon", *logs, "--", routes] if "--" not in logs:
            return build_lexicon(
                logs,
                routes=Path(routes),
                salt=salt or SystemRandom().randbytes(SALT_BYTES).hex(),
            ), False
        case _:
            raise ValueError(USAGE)


def main() -> int:
    if sys.argv[1:] == ["--help"] or sys.argv[1:] == ["-h"]:
        print(USAGE)
        return 0
    try:
        output, failed = run(sys.argv[1:])
    except (
        OSError,
        ValueError,
        UnreadableError,
        msgspec.MsgspecError,
    ) as error:
        print(error, file=sys.stderr)
        return 2
    print(output, end="")
    return int(failed)
