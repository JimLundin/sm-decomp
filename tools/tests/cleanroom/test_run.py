import os
import shutil
import sys
from pathlib import Path
lazy from collections.abc import Sequence

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet

from sm_tools.cleanroom.core.box_relay import ScanFile
from sm_tools.cleanroom.core.lexicon import Lexicon, salted_hash
from sm_tools.cleanroom.core.session import (
    names_answer,
    reply_body,
    request_body,
    session_argv,
)
from sm_tools.cleanroom.shell.export import baseline, init
from sm_tools.cleanroom.shell.lane import CleanroomError, Lane, git
from sm_tools.cleanroom.shell.run import check_probed, names, probe_at, wait_for
from sm_tools.cleanroom.shell.sandbox import (
    Sandbox,
    box_site,
    image,
    new,
    rustup_home,
)
from sm_tools.cleanroom.shell.session import post
from sm_tools.shell import process

REPO = Path(__file__).resolve().parent.parent.parent.parent
CLEANROOM = Path(sys.executable).with_name("cleanroom")
EXECUTABLE = 0o755
PLAIN_ROUTES = FrozenList((
    "patrickjohnston",
    "bank log",
    "c4a/logs",
    ".decode.md",
    "decode notes",
    "09486a2fd",
    "sm/src",
    "ram_map",
    "collab/reviews",
    "verify/src",
    "rom/sm.smc",
))
WORD = 8
REPEATED = 20_000


def lane_at(base: Path, name: str) -> Lane:
    lane = Lane(export=base / name, dir=base / f"{name}.lane")
    lane.export.mkdir(parents=True)
    lane.dir.mkdir(parents=True)
    init(lane.export)
    return lane


def fake_cli(base: Path, version: str) -> Path:
    cli = base / "claude"
    _ = cli.write_text(f"#!/bin/sh\necho '{version}'\n")
    cli.chmod(EXECUTABLE)
    return cli


@pytest.mark.slow
def test_the_probe_records_the_cli_and_refuses_a_changed_one(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("RUSTUP_HOME", str(rustup_home()))
    monkeypatch.setenv("HOME", str(tmp_path / "home"))
    lane = lane_at(tmp_path, "probe")
    lane.record_git()
    cli = fake_cli(tmp_path, "9.9.9 (Claude Code)")
    record = tmp_path / "cli-version"
    said, failed = probe_at(lane, repo=REPO, binary=cli, record=record)
    assert not failed, said
    assert "CONFINED\nCLI 9.9.9 (Claude Code)\nPROBE OK" in said
    assert record.read_text() == "9.9.9 (Claude Code)"
    check_probed(cli, record=record)
    _ = record.write_text("1.0.0 (Claude Code)")
    said, failed = probe_at(lane, repo=REPO, binary=cli, record=record)
    assert failed
    assert "the last passing probe ran 1.0.0" in said
    assert record.read_text() == "1.0.0 (Claude Code)"
    with pytest.raises(CleanroomError):
        check_probed(cli, record=record)


def test_the_cli_loads_no_settings_mcp_servers_or_commands_of_its_own() -> None:
    argv = session_argv("opus")
    following = dict(zip(argv, (*argv[1:], ""), strict=True))
    for flag in ("--bare", "--strict-mcp-config", "--disable-slash-commands"):
        assert flag in argv
    assert not following.get("--setting-sources")
    assert following.get("--mcp-config") == '{"mcpServers":{}}'


def test_the_scan_answers_counts_lines_and_new_bytes_and_never_the_words() -> (
    None
):
    lexicon = Lexicon(
        salt="s",
        addresses=FrozenOrderedSet((salted_hash("s", item="w:AB12"),)),
        routes=FrozenList(),
    )
    files = FrozenList((
        ScanFile(path="a.rs", head="fn f() {}\nlet x = 0xAB12;\n"),
        ScanFile(path="b.rs", head="0xAB12\nnew\n"),
    ))
    out, failed = names_answer(
        lexicon, files=files, starts=FrozenOrderedDict({"b.rs": "0xAB12\n"})
    )
    assert out == "a.rs\t1\t2\t26\nb.rs\t0\t\t4\n"
    assert failed


def charge(line: str) -> int:
    _, _, charged = line.rpartition("\t")
    return int(charged)


def scan_lane(base: Path) -> Lane:
    lane = lane_at(base, "haze")
    _ = (lane.dir / "export-root").write_text("")
    return lane


def test_a_request_cannot_name_a_file_s_start_and_pays_for_every_line(
    tmp_path: Path,
) -> None:
    lane = scan_lane(tmp_path)
    w = "let guess = 1;\n" * REPEATED
    path = "crates/clean/a/src/w.rs"
    named = (
        f"[[file]]\npath = \"{path}\"\nstart = '''{w}'''\nhead = '''{w}'''\n"
    )
    with pytest.raises(CleanroomError):
        _ = names(named.encode(), trusted=REPO, lane=lane.dir)
    row = f"[[file]]\npath = \"{path}\"\nhead = '''{w}'''\n"
    out, _ = names(f"{row}\n{row}".encode(), trusted=REPO, lane=lane.dir)
    charged = [charge(line) for line in out.splitlines()]
    assert charged == [len(w), len(w)]


def test_the_scan_reads_the_start_from_the_lane_s_baseline_alone(
    tmp_path: Path,
) -> None:
    lane = lane_at(tmp_path, "haze")
    path = "crates/clean/haze/src/lib.rs"
    (lane.export / path).parent.mkdir(parents=True)
    _ = (lane.export / path).write_text("//! Haze.\n")
    exported = git(lane.export)
    _ = exported("add", "-A")
    _ = exported("commit", "-q", "-m", "export")
    _ = lane.export_root.write_text(exported("rev-parse", "HEAD"))
    baseline(lane)
    shutil.rmtree(lane.export)
    request = request_body(
        FrozenList((
            ScanFile(path=path, head="//! Haze.\nx\n"),
            ScanFile(path="crates/clean/haze/src/new.rs", head="//! Haze.\n"),
        ))
    )
    out, _ = names(request, trusted=REPO, lane=lane.dir)
    assert out == f"{path}\t0\t\t2\ncrates/clean/haze/src/new.rs\t0\t\t10\n"


SERVER = """
import socket, sys
from pathlib import Path
with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
    listener.bind(sys.argv[1])
    listener.listen(1)
    connection, _ = listener.accept()
    with connection:
        request = b""
        while not request.endswith(b'head = "x"\\n'):
            request += connection.recv(4096)
        Path(sys.argv[2]).write_bytes(request)
        connection.sendall(b"HTTP/1.1 200 OK\\r\\n\\r\\na.rs\\t2\\t3,7\\n")
"""


def test_the_box_asks_the_relay_for_the_name_scan(tmp_path: Path) -> None:
    path, seen = tmp_path / "api.sock", tmp_path / "request"
    server = (sys.executable, "-I", "-c", SERVER, str(path), str(seen))
    with process.running(server, tmp_path / "relay.log"):
        wait_for(path, log=tmp_path / "relay.log")
        reply = post(
            path,
            body=request_body(FrozenList((ScanFile(path="a.rs", head="x"),))),
        )
    assert reply_body(reply) == "a.rs\t2\t3,7\n"
    request = seen.read_bytes().decode()
    assert request.startswith("POST /cleanroom/scan HTTP/1.1\r\n")
    assert request.endswith('[[file]]\npath = "a.rs"\nhead = "x"\n')


def boxed(sandbox: Sandbox, argv: Sequence[str]) -> process.Finished:
    name = f"cleanroom-probe-{os.getpid()}"
    return process.run(sandbox.command(name, argv=argv), stdin=b"")


@pytest.mark.slow
def test_the_box_reads_its_export_and_nothing_outside_it(
    tmp_path: Path,
) -> None:
    image()
    export, lane = tmp_path / "export", tmp_path / "lane"
    for folder in (export / ".git/info", export / ".git/hooks", lane):
        folder.mkdir(parents=True)
    _ = (export / ".git/config").write_text("")
    _ = (export / "inside.txt").write_text("inside")
    _ = (tmp_path / "outside.txt").write_text("outside")
    sandbox = new(export, repo=REPO, lane=lane)

    def wrote(path: Path) -> bool:
        argv = ("/bin/sh", "-c", f"echo x >> '{path}'")
        return not boxed(sandbox, argv).status

    def read(path: Path) -> bool:
        return not boxed(sandbox, ("/usr/bin/cat", str(path))).status

    assert wrote(export / "written.txt")
    git_files = ("config", "info/attributes", "hooks/pre-commit")
    assert not [name for name in git_files if wrote(export / ".git" / name)]
    assert boxed(sandbox, ("/usr/bin/cat", str(export / "inside.txt"))).stdout
    outside = (
        tmp_path / "outside.txt",
        REPO / "README.md",
        REPO / "docs/behaviours/samus-movement.decode.md",
        REPO / "tools/cleanroom/scan_lexicon/addresses",
        REPO / "tools/cleanroom/scan_lexicon/routes",
        Path("/opt/cleanroom/tools/cleanroom/scan_lexicon/salt"),
    )
    assert not [path for path in outside if read(path)]
    usage = boxed(sandbox, ("/opt/cleanroom/cleanroom",))
    assert usage.status == 2, usage.stderr
    assert usage.stderr == b"usage: cleanroom test\n"


def test_the_box_s_tools_hold_no_route_in_plain_text_or_hashed(
    tmp_path: Path,
) -> None:
    box_site(tmp_path / "site", repo=REPO)
    salt = (REPO / "tools/cleanroom/scan_lexicon/salt").read_text().strip()
    hashes = FrozenOrderedSet(
        swapped
        for plain in PLAIN_ROUTES
        for found in (
            salted_hash(salt, item=plain),
            salted_hash("route", item=plain),
        )
        for swapped in (found, int.from_bytes(found.to_bytes(WORD), "little"))
    )
    for path in (tmp_path / "site").rglob("*"):
        if path.is_file():
            data = path.read_bytes()
            text = data.lower().decode("utf-8", errors="replace")
            assert not [plain for plain in PLAIN_ROUTES if plain in text], path
            words = (
                int.from_bytes(data[at : at + WORD], "little")
                for at in range(len(data) - WORD + 1)
            )
            assert hashes.isdisjoint(words), path


def test_the_box_s_tools_are_refused_when_they_hold_a_route(
    tmp_path: Path,
) -> None:
    lexicon = Path("tools/cleanroom/scan_lexicon")
    _ = shutil.copytree(REPO / lexicon, tmp_path / "repo" / lexicon)
    routes = tmp_path / "repo" / lexicon / "routes"
    salt = (REPO / lexicon / "salt").read_text().strip()
    word = "cargo_status"
    _ = routes.write_text(
        f"{routes.read_text()}{len(word)} {salted_hash(salt, item=word):016x}\n"
    )
    with pytest.raises(CleanroomError, match="hold what the clean room hides"):
        box_site(tmp_path / "site", repo=tmp_path / "repo")


def test_the_host_relay_keeps_the_name_scan_protocol(tmp_path: Path) -> None:
    lexicon = tmp_path / "tools/cleanroom/scan_lexicon"
    lane = tmp_path / "fixture.lane"
    lexicon.mkdir(parents=True)
    lane.mkdir()
    _ = (lane / "export-root").write_text("fixture\n")
    _ = (lexicon / "salt").write_text("fixture\n")
    hashed = salted_hash("fixture", item="sprocket")
    _ = (lexicon / "routes").write_text(f"8 {hashed:016x}\n")
    _ = (lexicon / "addresses").write_text("")

    def invoke(command: str, head: str) -> process.Finished:
        request = f"[[file]]\npath = 'fixture.md'\nhead = '{head}'\n"
        return process.run(
            (str(CLEANROOM), command, str(lane)),
            cwd=tmp_path,
            stdin=request.encode(),
        )

    clean = invoke("--relay-names", "socket")
    hit = invoke("--relay-names", "sprocket")
    removed = invoke("names", "sprocket")
    assert (clean.status, clean.stdout) == (0, b"fixture.md\t0\t\t7\n")
    assert (hit.status, hit.stdout) == (1, b"fixture.md\t1\t1\t9\n")
    assert removed.status == 2
