from operator import add
from sys import executable
from typing import Final
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.shell.application.process import (
    folded_lines,
    foreground,
    output,
    timed,
)

CHILD: Final = """
import os, signal, socket, sys
from pathlib import Path

owner = os.getppid()
reader, writer = os.pipe()
if os.fork():
    if sys.argv[1] == "failed":
        os.close(writer)
        os.read(reader, 1)
        sys.exit(7)
    os.close(reader)
    if sys.argv[1] != "exited":
        sys.stdin.read()
    sys.exit(0)
if sys.argv[1] != "failed":
    os.close(writer)
if sys.argv[1] == "exited":
    os.read(reader, 1)
os.close(reader)
with socket.socket(socket.AF_UNIX) as completion:
    completion.connect("completion")
    if sys.argv[1] == "failed":
        os.write(writer, b"x")
        os.close(writer)
    elif sys.argv[1] != "timeout":
        os.kill(owner, signal.SIGINT)
    sys.stdin.read()
    Path("late").write_bytes(b"late")
    completion.sendall(b"late")
"""

PARENT: Final = """
import os, socket, sys
from subprocess import STDOUT, CalledProcessError, TimeoutExpired
from sm_tools.shell.interfaces.ci.check_output import stream_checks
from sm_tools.shell.application.process import foreground, lines, output, streamed, timed
from sm_tools.shell.interfaces.console import tee

command = (sys.executable, "-c", sys.argv[1], sys.argv[3])
with socket.socket(socket.AF_UNIX) as listener:
    listener.bind("completion")
    listener.listen()
    listener.settimeout(5)
    reader, lease = os.pipe()
    os.dup2(reader, 0)
    os.close(reader)
    try:
        match sys.argv[2]:
            case "streamed":
                streamed(*command)
            case "lines":
                lines(*command, consume=print)
            case "tee":
                tee(*command)
            case "checks":
                stream_checks(command)
            case "checked":
                foreground(command, check=True)
            case "timed":
                timed(*command, timeout=1)
            case "output":
                output(*command)
            case "redirected":
                with open("redirected", "wb") as log:
                    foreground(command, stdout=log, stderr=STDOUT, timeout=1)
    except KeyboardInterrupt:
        assert sys.argv[3] != "timeout"
    except TimeoutExpired:
        assert sys.argv[3] == "timeout"
    except CalledProcessError as failure:
        assert sys.argv[3] == "failed" and failure.returncode == 7
    else:
        raise AssertionError("command completed")
    finally:
        os.close(lease)
    child, _ = listener.accept()
    with child:
        child.settimeout(5)
        print("wrote late" if child.recv(4) else "stopped")
    try:
        os.waitpid(-1, os.WNOHANG)
    except ChildProcessError:
        print("reaped")
    else:
        print("had to reap")
"""


@pytest.mark.parametrize(
    ("runner", "ending"),
    FrozenList((
        ("streamed", "interrupted"),
        ("lines", "interrupted"),
        ("tee", "interrupted"),
        ("checks", "interrupted"),
        ("checked", "failed"),
        ("timed", "interrupted"),
        ("timed", "timeout"),
        ("output", "interrupted"),
        ("output", "exited"),
        ("redirected", "interrupted"),
        ("redirected", "timeout"),
    )),
)
def test_aborted_command_stops_descendants_before_its_lease_ends(
    runner: str,
    ending: str,
    tmp_path: Path,
) -> None:
    command = timed(
        executable,
        "-c",
        PARENT,
        CHILD,
        runner,
        ending,
        cwd=tmp_path,
        timeout=10,
    )
    assert command.returncode == 0, command.stderr
    assert command.stdout == "stopped\nreaped\n"


def test_interrupted_file_work_finishes_before_the_caller_releases_its_files(
    tmp_path: Path,
) -> None:
    script = """
import os, signal, threading
from pathlib import Path
from sm_tools.shell.application.io import file_task

released = threading.Event()
path = Path("published")
def publish():
    os.kill(os.getpid(), signal.SIGINT)
    if not released.wait(0.1):
        path.write_text("complete")

try:
    file_task(publish)
except KeyboardInterrupt:
    released.set()
    print(path.read_text())
"""
    result = timed(executable, "-c", script, cwd=tmp_path, timeout=10)
    assert result.returncode == 0, result.stderr
    assert result.stdout == "complete\n"


def test_folded_lines_keeps_merged_order_and_failure_status() -> None:
    script = """
import os
os.write(1, b"first\\n")
os.write(2, b"second\\n")
os.write(1, b"third")
raise SystemExit(7)
"""
    result = folded_lines(
        FrozenList((executable, "-c", script)), initial="", consume=add
    )
    assert result == ("first\nsecond\nthird", 7)


def test_binary_output_retains_stdin_and_failure_output() -> None:
    script = """
import sys
sys.stdout.buffer.write(sys.stdin.buffer.read())
sys.stderr.buffer.write(b"failure\\r\\n")
raise SystemExit(7)
"""
    arguments = (
        executable,
        "-c",
        script,
    )
    payload = b"\0\xff\r\n" * 20_000
    result = output(*arguments, stdin=payload)
    assert result.returncode == 7
    assert result.stdout == payload
    assert result.stderr == b"failure\r\n"


def test_timed_preserves_text_newlines_cwd_env_and_exit_status(
    tmp_path: Path,
) -> None:
    script = """
import os, sys
sys.stdout.buffer.write(os.getcwdb() + b"\\r\\n" + os.environb[b"VALUE"] + b"\\r")
sys.stderr.buffer.write(b"error\\rtail\\r\\n")
raise SystemExit(7)
"""
    result = timed(
        executable,
        "-c",
        script,
        cwd=tmp_path,
        env=FrozenOrderedDict((("VALUE", "test value"),)),
        timeout=10,
    )
    assert result.returncode == 7
    assert result.stdout == f"{tmp_path}\ntest value\n"
    assert result.stderr == "error\ntail\n"


def test_foreground_captures_text_with_redirected_stderr(
    tmp_path: Path,
) -> None:
    script = """
import sys
sys.stdout.buffer.write(b"answer\\r\\n")
print(sys.argv[1], file=sys.stderr)
"""
    with (
        (tmp_path / "errors").open("w", encoding="utf-8") as errors,
        (tmp_path / "answers").open("wb") as answers,
    ):
        result = foreground(
            FrozenList((executable, "-c", script, str(tmp_path))),
            stdout=answers,
            stderr=errors,
        )
    assert result.returncode == 0
    assert (tmp_path / "answers").read_bytes() == b"answer\r\n"
    assert result.stderr is None
    assert (tmp_path / "errors").read_text(encoding="utf-8") == f"{tmp_path}\n"
