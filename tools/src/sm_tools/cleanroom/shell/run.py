import os
import sys
import time
from contextlib import contextmanager
from pathlib import Path
lazy from collections.abc import Generator, Sequence

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.cleanroom.core.export import PLAN, area_crate
from sm_tools.cleanroom.core.lanes import git_breach_refusal
from sm_tools.cleanroom.core.scan import utf8
from sm_tools.cleanroom.core.session import (
    PORT,
    PROBE,
    SOCKET,
    TOOLS,
    box_argv,
    names_answer,
    probe_outside,
    probe_verdict,
    probed_refusal,
    relay_values,
    run_verdict,
)
from sm_tools.cleanroom.shell.box_relay import scan_files
from sm_tools.cleanroom.shell.export import checked_brief
from sm_tools.cleanroom.shell.lane import (
    CleanroomError,
    Lane,
    accepted,
    exports_root,
    git,
    git_breaches,
    output,
    read_text,
    refuse,
    repository,
    write_text,
)
from sm_tools.cleanroom.shell.rules import LEXICON, load_lexicon
from sm_tools.cleanroom.shell.sandbox import Sandbox, image, new, which
from sm_tools.shell import process
from sm_tools.shell.repository_data import model_crates

RELAY = "sm_tools.cleanroom.shell.box_relay"
BOX = "tools/src/sm_tools/cleanroom/shell/box.py"
RELAY_SECONDS = 10
POLL_SECONDS = 0.1


def cli() -> Path:
    found = os.environ.get("CLAUDE_BIN")
    return Path(found) if found else which("claude")


def version(binary: Path) -> str:
    return output((str(binary), "--version")).strip()


def probed() -> Path:
    return exports_root() / "cli-version"


def check_probed(binary: Path, record: Path) -> None:
    last = record.read_text(encoding="utf-8") if record.is_file() else ""
    refuse(probed_refusal(version(binary), last))


def no_breach(lane: Lane) -> None:
    refuse(git_breach_refusal("\n".join(git_breaches(lane))))


def probe(name: str) -> tuple[str, bool]:
    return probe_at(Lane.of(name), repository(), cli(), probed())


def boxed_output(cell: Sandbox, name: str, argv: Sequence[str]) -> str:
    done = process.run(cell.command(name, argv), stdin=b"")
    return done.stdout.decode("utf-8", errors="replace")


def probe_at(
    lane: Lane, repo: Path, binary: Path, record: Path
) -> tuple[str, bool]:
    no_breach(lane)
    image()
    cell = new(lane.export, repo, lane.dir).mounted((
        (binary, f"{TOOLS}/claude", False),
    ))
    outside = probe_outside(
        str(repo), str(lane.dir), str(record), os.environ.get("HOME", "")
    )
    container = f"cleanroom-probe-{lane.export.name}-{os.getpid()}"
    confined = boxed_output(
        cell, container, ("/bin/sh", "-c", PROBE, "probe", *outside)
    )
    seen = boxed_output(cell, container, (f"{TOOLS}/claude", "--version"))
    last = record.read_text(encoding="utf-8") if record.is_file() else None
    said, failed = probe_verdict(confined, seen.strip(), last, str(record))
    if not failed:
        write_text(record, seen.strip())
    return said, failed


def relay_command(*args: str) -> FrozenList[str]:
    return FrozenList((sys.executable, "-I", "-m", RELAY, *args))


def auth() -> str:
    found = os.environ.get("CLEANROOM_AUTH")
    return found or str(Path.home() / ".claude/settings.json")


def wait_for(path: Path, log: Path) -> None:
    deadline = time.monotonic() + RELAY_SECONDS
    while not path.exists():
        if time.monotonic() > deadline:
            message = f"the relay didn't start; see {log}"
            raise CleanroomError(message)
        time.sleep(POLL_SECONDS)


@contextmanager
def relay(
    repo: Path, lane: Path, model: str
) -> Generator[FrozenOrderedDict[str, str]]:
    settings = auth()
    values = relay_values(output(relay_command("env", settings, PORT)))
    socket = lane / "api.sock"
    socket.unlink(missing_ok=True)
    scanner = str(Path(sys.executable).with_name("cleanroom"))
    serve = relay_command(
        "serve",
        str(socket),
        settings,
        str(os.getpid()),
        "--scan",
        scanner,
        str(repo),
        model,
    )
    with process.running(serve, log=lane / "relay.log"):
        wait_for(socket, lane / "relay.log")
        yield values


def session(lane: Lane, repo: Path, binary: Path, name: str) -> int:
    crates = model_crates(repo / PLAN)
    area = accepted(area_crate(crates, name.removesuffix("-review")))
    model = os.environ.get("CLEANROOM_MODEL", "opus")
    with relay(repo, lane.dir, f"crates/clean/{area}") as values:
        cell = (
            new(lane.export, repo, lane.dir)
            .with_environment(
                FrozenOrderedDict({**values, "DISABLE_AUTOUPDATER": "1"})
            )
            .mounted((
                (binary, f"{TOOLS}/claude", False),
                (repo / BOX, f"{TOOLS}/box.py", False),
                (lane.dir / "api.sock", SOCKET, True),
            ))
        )
        container = f"cleanroom-{name}-{os.getpid()}"
        return process.redirected(
            cell.command(container, box_argv(model)),
            stdin=lane.brief,
            stdout=lane.dir / "transcript.jsonl",
            log=lane.dir / "stderr.txt",
        )


def run(name: str, brief: Path | None = None) -> tuple[str, bool]:
    lane = Lane.of(name)
    repo = repository()
    if not (lane.export / ".git").is_dir():
        message = f"no export at {lane.export}"
        raise CleanroomError(message)
    binary = cli()
    check_probed(binary, probed())
    if brief is not None:
        write_text(lane.brief, checked_brief(repo, brief))
    no_breach(lane)
    image()
    status = session(lane, repo, binary, name)
    return run_verdict(
        name,
        str(lane.dir / "transcript.jsonl"),
        git_breaches(lane),
        status,
        str(lane.dir / "stderr.txt"),
    )


def start(baseline: Path, root: str, path: str) -> str | None:
    done = git(baseline).raw("cat-file", "blob", f"{root}:{path}")
    return None if done.status else utf8(done.stdout)


def names(request: bytes, trusted: Path, lane: Path) -> tuple[str, bool]:
    lexicon = load_lexicon(trusted / LEXICON)
    files = scan_files(request)
    if files is None:
        message = "the scan request isn't [[file]] rows of path and head"
        raise CleanroomError(message)
    root = read_text(lane / "export-root").strip()
    starts = FrozenOrderedDict(
        (file.path, start(lane / "baseline.git", root, file.path))
        for file in files
    )
    return names_answer(lexicon, files, starts)
