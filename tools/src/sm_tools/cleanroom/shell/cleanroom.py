import re
import stat
import sys
from pathlib import Path
from random import SystemRandom
lazy from collections.abc import Iterator, Sequence

from ordered import FrozenList, FrozenOrderedSet

from sm_tools.cleanroom.core import mirror
from sm_tools.cleanroom.core.lexicon import Plain, lines, normalise
from sm_tools.repository import rust

LEXICON = Path("tools/cleanroom/scan_lexicon")
SALT_BYTES = 8
MIRROR_OPERANDS = 2
CODE_FIELDS = 3
HASH = re.compile(r"[+]?[0-9a-fA-F]+")
DECIMAL = re.compile(r"[+]?[0-9]+")
INVALID_VALUE = "invalid unsigned value in the lexicon"
MAX_U64 = (1 << 64) - 1
MAX_U32 = (1 << 32) - 1
USAGE = """usage: cleanroom lexicon LOGS_DIR... -- WORDS ROUTES
       cleanroom mirror [--lexicon DIR] SPEC DECODE MODEL..."""


def read(path: Path) -> str:
    return (
        sys.stdin.buffer.read() if path == Path("-") else path.read_bytes()
    ).decode("utf-8")


def files(path: Path) -> Iterator[Path]:
    if stat.S_ISDIR(path.stat().st_mode):
        for child in sorted(path.iterdir()):
            yield from files(child)
    else:
        yield path


def add_markers(plain: Plain, words: str, routes: str) -> None:
    for line in lines(words):
        word = line.partition("#")[0].strip()
        if word:
            plain.names[f"u:{normalise(word)}"] = None
    for line in lines(routes):
        if line:
            plain.routes[line.lower()] = None


def build_lexicon(
    logs: Sequence[str], words: Path, routes: Path, salt: str
) -> str:
    plain = Plain()
    for directory in logs:
        for log in sorted(files(Path(directory))):
            if log.suffix == ".txt":
                plain.bank_log(read(log))
    sources = Path("crates/verify/src")
    original = sources / "source.rs"
    plain.observer_rust(rust.rust_tokens(read(original)))
    for source in sorted(files(sources)):
        if source.suffix == ".rs" and source.name != original.name:
            plain.observer_rust(rust.rust_tokens(read(source)))
    plain.observer_rust(rust.rust_tokens(read(Path("crates/data/src/pose.rs"))))
    for path in sorted(Path("docs/behaviours").glob("*.decode.md")):
        plain.decode_notes(read(path))
    add_markers(plain, read(words), read(routes))
    outputs, summary = plain.contents(salt)
    LEXICON.mkdir(parents=True, exist_ok=True)
    for name, body in outputs.items():
        _ = (LEXICON / name).write_text(body, encoding="utf-8")
    return summary


def unsigned(
    value: str, pattern: re.Pattern[str], base: int, maximum: int
) -> int:
    if pattern.fullmatch(value):
        number = int(value, base)
        if number <= maximum:
            return number
    raise ValueError(INVALID_VALUE)


def parse_hash(value: str) -> int:
    return unsigned(value, HASH, 16, MAX_U64)


def load_routines(lexicon: Path) -> mirror.Vocabulary:
    salt = read(lexicon / "salt").strip()
    addresses = FrozenOrderedSet(
        parse_hash(line) for line in lines(read(lexicon / "addresses")) if line
    )
    for filename in ("names", "fields"):
        for line in lines(read(lexicon / filename)):
            if line:
                _ = parse_hash(line)
    for line in lines(read(lexicon / "codes")):
        columns = line.split(" ")
        if len(columns) >= CODE_FIELDS:
            table, code, value = columns[:CODE_FIELDS]
            _ = unsigned(table, DECIMAL, 10, MAX_U32)
            _ = unsigned(code, DECIMAL, 10, MAX_U32)
            _ = parse_hash(value)
    for line in lines(read(lexicon / "routes")):
        if line:
            length, _, value = line.partition(" ")
            _ = unsigned(length, DECIMAL, 10, MAX_U64)
            _ = parse_hash(value)
    return mirror.Vocabulary(salt, addresses)


def visible_models(
    models: Sequence[tuple[str, str]],
) -> Iterator[mirror.Function]:
    for path, text in models:
        for line, name, body in rust.mirror_functions(text.encode()):
            yield mirror.Function(path, line, name, body)


def run(args: Sequence[str], *, salt: str | None = None) -> tuple[str, bool]:
    match list(args):
        case ["lexicon", *logs, "--", words, routes] if "--" not in logs:
            return build_lexicon(
                logs,
                Path(words),
                Path(routes),
                salt or SystemRandom().randbytes(SALT_BYTES).hex(),
            ), False
        case ["mirror", *paths]:
            pass
        case _:
            raise ValueError(USAGE)
    lexicon = None
    while len(paths) >= MIRROR_OPERANDS and paths[0] == "--lexicon":
        argument = paths[1]
        if argument.startswith("--"):
            raise ValueError(USAGE)
        if lexicon is None:
            lexicon = Path(argument)
        paths = paths[MIRROR_OPERANDS:]
    if len(paths) < MIRROR_OPERANDS or any(
        path.startswith("--") for path in paths
    ):
        raise ValueError(USAGE)
    lexicon = lexicon or LEXICON
    spec, decode, *model = paths
    vocabulary = load_routines(lexicon)
    models = [
        (str(path), read(path))
        for root in model
        for path in files(Path(root))
        if path.suffix == ".rs"
    ]
    findings, summary, failed = mirror.check(
        spec,
        read(Path(spec)),
        "" if decode == "-" else read(Path(decode)),
        FrozenList(visible_models(models)),
        vocabulary,
    )
    return mirror.report(findings) + summary, failed


def main() -> int:
    if sys.argv[1:] in (["--help"], ["-h"]):
        print(USAGE)
        return 0
    try:
        output, failed = run(sys.argv[1:])
    except (OSError, ValueError) as error:
        print(error, file=sys.stderr)
        return 2
    print(output, end="")
    return int(failed)
