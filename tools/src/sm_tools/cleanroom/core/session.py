from ast import Import, ImportFrom, parse, walk
from pathlib import PurePosixPath
from typing import Final
lazy from collections.abc import Iterator, Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
lazy from std.collections import OrderedSet

from sm_tools.cleanroom.core.lanes import Refusal
from sm_tools.cleanroom.core.lexicon import Lexicon, lines
from sm_tools.cleanroom.core.scan import added
from sm_tools.cleanroom.core.toml_text import toml_text
lazy from sm_tools.cleanroom.core.box_relay import ScanFile

IMAGE: Final = "sm-cleanroom-root:1"
BOX_TMP: Final = PurePosixPath("/", "tmp")
TOOLS: Final = "/opt/cleanroom"
RUSTUP: Final = "/opt/rustup"
SOCKET: Final = "/opt/cleanroom/api.sock"
PORT: Final = "8765"
SESSION_SECONDS: Final = "21600"
SCAN_TARGET: Final = "/cleanroom/scan"
BOX_PYTHON: Final = f"{TOOLS}/python/bin/python3"
BOX_SITE: Final = f"{TOOLS}/site"
SESSION_MODULE: Final = "sm_tools.cleanroom.shell.session"
PROXIES: Final = FrozenList((
    "cargo",
    "cargo-clippy",
    "cargo-fmt",
    "clippy-driver",
    "rustc",
    "rustdoc",
    "rustfmt",
    "rustup",
))
TRUSTED: Final = FrozenList(("Cargo.toml", "tools/cleanroom/allowed_deps.txt"))
SESSION_TRUSTED: Final = FrozenList((
    "deny.toml",
    "docs/architecture/domains.toml",
))
SYSTEM: Final = FrozenList(("/usr", "/etc/alternatives", "/etc/ld.so.cache"))
CONTAINER: Final = FrozenList((
    "run",
    "--rm",
    "-i",
    "--pull=never",
    "--network",
    "none",
    "--read-only",
    "--tmpfs",
    f"{BOX_TMP}:rw,nosuid,nodev,mode=1777,size=2g",
    "--memory",
    "12g",
    "--pids-limit",
    "4096",
    "--cap-drop",
    "ALL",
    "--security-opt",
    "no-new-privileges",
))
BOX_ENVIRONMENT: Final = FrozenOrderedDict({
    "PATH": f"{TOOLS}/bin:{TOOLS}:/usr/local/bin:/usr/bin:/bin",
    "HOME": str(BOX_TMP),
    "TMPDIR": str(BOX_TMP),
    "CARGO_HOME": str(BOX_TMP / ".cargo"),
    "RUSTUP_HOME": RUSTUP,
    "SHELL": "/bin/bash",
    "LANG": "C.UTF-8",
    "GIT_CONFIG_NOSYSTEM": "1",
    "GIT_AUTHOR_NAME": "implementer",
    "GIT_AUTHOR_EMAIL": "implementer@cleanroom.invalid",
    "GIT_COMMITTER_NAME": "implementer",
    "GIT_COMMITTER_EMAIL": "implementer@cleanroom.invalid",
})
PROBE: Final = (
    "ok=1; touch .probe && rm .probe || { echo 'cannot write the export'; "
    'ok=0; }; for p in "$@"; do if ls "$p" >/dev/null 2>&1; then echo '
    '"reads $p"; ok=0; else echo "cannot read $p"; fi; done; [ $ok = 1 ] '
    "&& echo CONFINED"
)
LAUNCHER: Final = (
    "#!/bin/sh\n"
    f'exec {BOX_PYTHON} -I -c \'import sys; sys.path.insert(0, "{BOX_SITE}"); '
    f'from {SESSION_MODULE} import main; sys.exit(main(sys.argv[1:], out=sys.stdout, err=sys.stderr))\' "$@"\n'
)


def mount(
    source: str, *, target: str, writable: bool
) -> FrozenList[str] | Refusal:
    if any(mark in text for text in (source, target) for mark in ",\n"):
        return Refusal(
            text=f"can't mount {source}: it holds a comma or a newline"
        )
    mode = "" if writable else ",readonly"
    return FrozenList(("--mount", f"type=bind,src={source},dst={target}{mode}"))


def environment(values: Mapping[str, str]) -> FrozenList[str]:
    return FrozenList(
        part
        for key, value in values.items()
        for part in ("--env", f"{key}={value}")
    )


def user(uid: int, *, gid: int, workdir: str) -> FrozenList[str]:
    return FrozenList(("--user", f"{uid}:{gid}", "--workdir", workdir))


def passwd(uid: int, *, gid: int) -> str:
    return f"implementer:x:{uid}:{gid}::{BOX_TMP}:/bin/sh\n"


def group(gid: int) -> str:
    return f"implementer:x:{gid}:\n"


def session_argv(model: str) -> FrozenList[str]:
    return FrozenList((
        f"{TOOLS}/claude",
        "-p",
        "--verbose",
        "--output-format",
        "stream-json",
        "--model",
        model,
        "--bare",
        "--setting-sources",
        "",
        "--strict-mcp-config",
        "--mcp-config",
        '{"mcpServers":{}}',
        "--disable-slash-commands",
        "--tools",
        "Read,Edit,Write,Bash,Glob,Grep",
        "--permission-mode",
        "bypassPermissions",
    ))


def box_argv(model: str) -> FrozenList[str]:
    return FrozenList((
        "/usr/bin/python3",
        "-I",
        f"{TOOLS}/box.py",
        "box",
        PORT,
        SOCKET,
        SESSION_SECONDS,
        "--",
        *session_argv(model),
    ))


def probe_outside(
    repo: str, *, lane: str, record: str, home: str
) -> FrozenList[str]:
    return FrozenList((
        f"{repo}/AGENTS.md",
        lane,
        record,
        home,
        f"{TOOLS}/tools/cleanroom/scan_lexicon",
    ))


def probe_verdict(
    confined: str, *, version: str, last: str | None, record: str
) -> tuple[str, bool]:
    seen = f"{confined}CLI {version}\n"
    if "CONFINED" not in lines(confined) or not version:
        return (
            f"{seen}PROBE FAILED: the box is not confined or its CLI didn't run\n",
            True,
        )
    if last is not None and last.strip() != version:
        return (
            f"{seen}PROBE FAILED: the CLI is {version}, the last passing probe ran {last.strip()}; review what the new CLI changes in its flags, then delete {record} and probe again\n",
            True,
        )
    return f"{seen}PROBE OK {version}\n", False


def probed_refusal(now: str, *, last: str) -> Refusal | None:
    if last.strip() == now:
        return None
    return Refusal(
        text=f"the CLI is {now} and no passing probe ran it; run `cleanroom run --probe NAME` first"
    )


def run_verdict(
    name: str,
    *,
    transcript: str,
    breaches: Sequence[str],
    status: int,
    stderr: str,
) -> tuple[str, bool]:
    head = f"transcript {transcript}\n"
    if breaches:
        listed = "\n".join(breaches)
        return (
            f"{head}RUN BREACH {name}: the export's .git holds what no session's git leaves, and the import will refuse it:\n{listed}\n",
            True,
        )
    if status:
        return (
            f"{head}RUN FAILED {name}: the box exited {status}; see {stderr}\n",
            True,
        )
    return f"{head}RUN OK {name}\n", False


def request_body(files: Sequence[ScanFile]) -> bytes:
    rows = FrozenList(
        FrozenOrderedDict({"path": file.path, "head": file.head})
        for file in files
    )
    return toml_text(FrozenOrderedDict({"file": rows})).encode()


def new_bytes(head: str, *, start: str | None) -> int:
    held = FrozenOrderedSet(lines(start or ""))
    return sum(
        len(line.encode()) + 1 for line in lines(head) if line not in held
    )


def answer(
    lexicon: Lexicon, *, file: ScanFile, start: str | None
) -> tuple[str, int]:
    found = added(lexicon, path=file.path, start=start, head=file.head)
    hit_lines = ",".join(
        str(line) for line in sorted(FrozenOrderedSet(f.line for f in found))
    )
    shown = f"{file.path}\t{len(found)}\t{hit_lines}\t{new_bytes(file.head, start=start)}\n"
    return shown, len(found)


def names_answer(
    lexicon: Lexicon,
    *,
    files: Sequence[ScanFile],
    starts: Mapping[str, str | None],
) -> tuple[str, bool]:
    answers = FrozenList(
        answer(lexicon, file=file, start=starts.get(file.path))
        for file in files
    )
    return "".join(text for text, _ in answers), sum(
        count for _, count in answers
    ) > 0


def reply_body(reply: bytes) -> str | Refusal:
    head, _, text = reply.decode("utf-8", errors="replace").partition(
        "\r\n\r\n"
    )
    if not head.startswith(("HTTP/1.1 200", "HTTP/1.0 200")):
        status = next(iter(lines(head)), "")
        return Refusal(text=f"the clean-room scan refused: {status}")
    return text


def scan_post(body: bytes) -> bytes:
    return (
        f"POST {SCAN_TARGET} HTTP/1.1\r\nHost: relay\r\nContent-Type: application/toml\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n"
    ).encode() + body


def hit_line(line: str) -> tuple[str, int] | Refusal:
    match line.split("\t"):
        case [path, hits, numbers, *_] if hits.isdigit():
            pass
        case _:
            return Refusal(text=f"the clean-room scan answered {line}")
    at = f", on lines {numbers}" if numbers else ""
    count = int(hits)
    shown = (
        f"{path}: {count} words the original's code uses{at}\n" if count else ""
    )
    return shown, count


def name_hits(answers: str) -> tuple[str, int] | Refusal:
    found = FrozenList(hit_line(line) for line in lines(answers))
    bad = next((item for item in found if isinstance(item, Refusal)), None)
    if bad is not None:
        return bad
    counted = FrozenList(
        item for item in found if not isinstance(item, Refusal)
    )
    return "".join(text for text, _ in counted), sum(n for _, n in counted)


def test_failures(
    rules: int, *, names: int, statuses: Mapping[str, int]
) -> FrozenList[str]:
    counted = (
        *((f"code rules ({rules})",) if rules else ()),
        *((f"names ({names})",) if names else ()),
    )
    return FrozenList((
        *counted,
        *(label for label, status in statuses.items() if status),
    ))


def test_verdict(failed: Sequence[str]) -> tuple[str, bool]:
    if failed:
        return f"TEST FAILED: {', '.join(failed)}\n", True
    return "TEST OK\n", False


def imported_names(source: str) -> Iterator[str]:
    for node in walk(parse(source)):
        match node:
            case Import(names=names):
                yield from (alias.name for alias in names)
            case ImportFrom(module=str() as module, names=names):
                yield module
                yield from (f"{module}.{alias.name}" for alias in names)
            case _:
                pass


def parents(module: str) -> Iterator[str]:
    parts = module.split(".")
    yield from (".".join(parts[:end]) for end in range(1, len(parts) + 1))


def imported_modules(
    sources: Mapping[str, str], *, module: str
) -> Iterator[str]:
    return (
        parent
        for name in imported_names(sources.get(module, ""))
        for parent in parents(name)
        if parent in sources
    )


def closure(sources: Mapping[str, str], *, entry: str) -> FrozenOrderedSet[str]:
    entries = (name for name in parents(entry) if name in sources)
    return closure_of(sources, found=FrozenOrderedSet(entries))


def closure_of(
    sources: Mapping[str, str], *, found: OrderedSet[str]
) -> FrozenOrderedSet[str]:
    grown = FrozenOrderedSet((
        *found,
        *(
            name
            for module in found
            for name in imported_modules(sources, module=module)
        ),
    ))
    return grown if grown == found else closure_of(sources, found=grown)


def relay_values(text: str) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (key, value)
        for line in lines(text)
        for key, separator, value in (line.partition("="),)
        if separator
    )
