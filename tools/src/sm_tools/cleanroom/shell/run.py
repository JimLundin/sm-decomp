import os
from contextlib import contextmanager
from os import getpid
from pathlib import Path
from sys import executable
from time import monotonic, sleep
from typing import Final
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
from sm_tools.cleanroom.shell.sandbox import Mount, Sandbox, image, new, which
from sm_tools.shell import process
from sm_tools.shell.repository_data import model_crates

RELAY: Final = "sm_tools.cleanroom.shell.box_relay"
BOX: Final = "tools/src/sm_tools/cleanroom/shell/box.py"
RELAY_SECONDS: Final = 10
POLL_SECONDS: Final = 0.1


def cli() -> Path:
    found = os.environ.get("CLAUDE_BIN")
    return Path(found) if found else which("claude")


def version(binary: Path) -> str:
    return output((str(binary), "--version")).strip()


def probed() -> Path:
    return exports_root() / "cli-version"


def check_probed(binary: Path, *, record: Path) -> None:
    last = record.read_text(encoding="utf-8") if record.is_file() else ""
    refuse(probed_refusal(version(binary), last=last))


def no_breach(lane: Lane) -> None:
    refuse(git_breach_refusal("\n".join(git_breaches(lane))))


def probe(name: str) -> tuple[str, bool]:
    return probe_at(
        Lane.of(name), repo=repository(), binary=cli(), record=probed()
    )


def boxed_output(cell: Sandbox, *, name: str, argv: Sequence[str]) -> str:
    done = process.run(cell.command(name, argv=argv), stdin=b"")
    return done.stdout.decode("utf-8", errors="replace")


def probe_at(
    lane: Lane, *, repo: Path, binary: Path, record: Path
) -> tuple[str, bool]:
    no_breach(lane)
    image()
    cell = new(lane.export, repo=repo, lane=lane.dir).mounted((
        Mount(source=binary, target=f"{TOOLS}/claude", writable=False),
    ))
    outside = probe_outside(
        str(repo),
        lane=str(lane.dir),
        record=str(record),
        home=os.environ.get("HOME", ""),
    )
    container = f"cleanroom-probe-{lane.export.name}-{getpid()}"
    confined = boxed_output(
        cell, name=container, argv=("/bin/sh", "-c", PROBE, "probe", *outside)
    )
    seen = boxed_output(
        cell, name=container, argv=(f"{TOOLS}/claude", "--version")
    )
    last = record.read_text(encoding="utf-8") if record.is_file() else None
    said, failed = probe_verdict(
        confined, version=seen.strip(), last=last, record=str(record)
    )
    if not failed:
        write_text(record, text=seen.strip())
    return said, failed


def relay_command(*args: str) -> FrozenList[str]:
    return FrozenList((executable, "-I", "-m", RELAY, *args))


def auth() -> str:
    found = os.environ.get("CLEANROOM_AUTH")
    return found or str(Path.home() / ".claude/settings.json")


def wait_for(path: Path, *, log: Path) -> None:
    deadline = monotonic() + RELAY_SECONDS
    while not path.exists():
        if monotonic() > deadline:
            message = f"the relay didn't start; see {log}"
            raise CleanroomError(message)
        sleep(POLL_SECONDS)


@contextmanager
def relay(
    repo: Path, *, lane: Path, model: str
) -> Generator[FrozenOrderedDict[str, str]]:
    settings = auth()
    values = relay_values(output(relay_command("env", settings, PORT)))
    socket = lane / "api.sock"
    socket.unlink(missing_ok=True)
    scanner = str(Path(executable).with_name("cleanroom"))
    serve = relay_command(
        "serve",
        str(socket),
        settings,
        str(getpid()),
        "--scan",
        scanner,
        str(repo),
        model,
    )
    with process.running(serve, lane / "relay.log"):
        wait_for(socket, log=lane / "relay.log")
        yield values


def session(lane: Lane, *, repo: Path, binary: Path, name: str) -> int:
    crates = model_crates(repo / PLAN)
    area = accepted(area_crate(crates, domain=name.removesuffix("-review")))
    model = os.environ.get("CLEANROOM_MODEL", "opus")
    with relay(repo, lane=lane.dir, model=f"crates/clean/{area}") as values:
        cell = (
            new(lane.export, repo=repo, lane=lane.dir)
            .with_environment(
                FrozenOrderedDict({**values, "DISABLE_AUTOUPDATER": "1"})
            )
            .mounted((
                Mount(source=binary, target=f"{TOOLS}/claude", writable=False),
                Mount(
                    source=repo / BOX, target=f"{TOOLS}/box.py", writable=False
                ),
                Mount(
                    source=lane.dir / "api.sock", target=SOCKET, writable=True
                ),
            ))
        )
        container = f"cleanroom-{name}-{getpid()}"
        return process.redirected(
            cell.command(container, argv=box_argv(model)),
            lane.brief,
            lane.dir / "transcript.jsonl",
            lane.dir / "stderr.txt",
        )


def run(name: str, *, brief: Path | None = None) -> tuple[str, bool]:
    lane = Lane.of(name)
    repo = repository()
    if not (lane.export / ".git").is_dir():
        message = f"no export at {lane.export}"
        raise CleanroomError(message)
    binary = cli()
    check_probed(binary, record=probed())
    if brief is not None:
        write_text(lane.brief, text=checked_brief(repo, brief=brief))
    no_breach(lane)
    image()
    status = session(lane, repo=repo, binary=binary, name=name)
    return run_verdict(
        name,
        transcript=str(lane.dir / "transcript.jsonl"),
        breaches=git_breaches(lane),
        status=status,
        stderr=str(lane.dir / "stderr.txt"),
    )


def start(baseline: Path, *, root: str, path: str) -> str | None:
    done = git(baseline).raw("cat-file", "blob", f"{root}:{path}")
    return None if done.status else utf8(done.stdout)


def names(request: bytes, *, trusted: Path, lane: Path) -> tuple[str, bool]:
    lexicon = load_lexicon(trusted / LEXICON)
    files = scan_files(request)
    if files is None:
        message = "the scan request isn't [[file]] rows of path and head"
        raise CleanroomError(message)
    root = read_text(lane / "export-root").strip()
    starts = FrozenOrderedDict(
        (file.path, start(lane / "baseline.git", root=root, path=file.path))
        for file in files
    )
    return names_answer(lexicon, files=files, starts=starts)
