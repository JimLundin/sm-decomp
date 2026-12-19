from sys import executable

import pytest
from std.collections import FrozenList

from sm_tools.shell.process import timed


@pytest.mark.parametrize("runner", FrozenList(("streamed", "lines", "checks")))
def test_interrupted_command_stops_before_its_lease_ends(runner: str) -> None:
    child = """
import os, signal, sys
os.kill(os.getppid(), signal.SIGINT)
sys.stdin.read()
"""
    parent = """
import os, sys
from sm_tools.ci.shell.check_output import stream_checks
from sm_tools.shell.process import lines, streamed
reader, lease = os.pipe()
os.dup2(reader, 0)
command = (sys.executable, "-c", sys.argv[1])
try:
    match sys.argv[2]:
        case "streamed":
            streamed(*command)
        case "lines":
            lines(*command, consume=print)
        case "checks":
            stream_checks(command)
except KeyboardInterrupt:
    try:
        os.waitpid(-1, os.WNOHANG)
    except ChildProcessError:
        print("reaped")
    else:
        print("unreaped")
finally:
    os.close(lease)
"""
    command = timed(executable, "-c", parent, child, runner, timeout=10)
    assert command.returncode == 0, command.stderr
    assert command.stdout == "reaped\n"
