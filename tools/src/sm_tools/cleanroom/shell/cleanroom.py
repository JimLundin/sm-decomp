import stat
import sys
from pathlib import Path
from random import SystemRandom
lazy from collections.abc import Iterator, Sequence

from sm_tools.cleanroom.core.lexicon import Plain, lines, normalise
from sm_tools.repository import rust

LEXICON = Path("tools/cleanroom/scan_lexicon")
SALT_BYTES = 8
USAGE = "usage: cleanroom lexicon LOGS_DIR... -- WORDS ROUTES"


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
        word, _, _ = line.partition("#")
        if word.strip():
            plain.names |= {f"u:{normalise(word.strip())}": None}
    plain.routes |= dict.fromkeys(
        line.lower() for line in lines(routes) if line
    )


def bank_logs(plain: Plain, logs: Sequence[str]) -> None:
    for directory in logs:
        for log in sorted(files(Path(directory))):
            if log.suffix == ".txt":
                plain.bank_log(read(log))


def observe_sources(plain: Plain) -> None:
    sources = Path("crates/verify/src")
    original = sources / "source.rs"
    plain.observer_rust(rust.rust_tokens(read(original)))
    for source in sorted(files(sources)):
        if source.suffix == ".rs" and source.name != original.name:
            plain.observer_rust(rust.rust_tokens(read(source)))
    plain.observer_rust(rust.rust_tokens(read(Path("crates/data/src/pose.rs"))))


def build_lexicon(
    logs: Sequence[str], words: Path, routes: Path, salt: str
) -> str:
    plain = Plain()
    bank_logs(plain, logs)
    observe_sources(plain)
    for path in sorted(Path("docs/behaviours").glob("*.decode.md")):
        plain.decode_notes(read(path))
    add_markers(plain, read(words), read(routes))
    outputs, summary = plain.contents(salt)
    LEXICON.mkdir(parents=True, exist_ok=True)
    for name, body in outputs.items():
        _ = (LEXICON / name).write_text(body, encoding="utf-8")
    return summary


def run(args: Sequence[str], *, salt: str | None = None) -> tuple[str, bool]:
    match list(args):
        case ["lexicon", *logs, "--", words, routes] if "--" not in logs:
            return build_lexicon(
                logs,
                Path(words),
                Path(routes),
                salt or SystemRandom().randbytes(SALT_BYTES).hex(),
            ), False
        case _:
            raise ValueError(USAGE)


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
