from typing import Final

COMMAND: Final = r"""
import errno
import os
import socket
import subprocess
import sys
from pathlib import Path

def denied(action):
    try:
        action()
    except OSError as failure:
        assert failure.errno in {errno.EACCES, errno.ENOENT, errno.EPERM, errno.EROFS}
    else:
        raise AssertionError("a denied operation succeeded")

assert Path("/workspace/visible").read_text() == "synthetic visible"
denied(lambda: Path("/workspace/visible").write_text("changed"))
denied(lambda: Path("/workspace/hidden").read_text())
denied(lambda: Path("/state/auth.json").read_text())
denied(lambda: Path("/workspace/.git/HEAD").read_text())

assert "OPENAI_API_KEY" not in os.environ
assert "OPENAI_BASE_URL" not in os.environ
for proc in Path("/proc").glob("[0-9]*"):
    environment = (proc / "environ").read_bytes()
    assert b"synthetic-frontend-credential" not in environment
    assert b"gateway.example.invalid" not in environment
    denied(lambda: (proc / "root/state/auth.json").read_text())
    for fd in (proc / "fd").glob("*"):
        try:
            target = fd.readlink()
        except (PermissionError, FileNotFoundError):
            continue
        assert not str(target).startswith("/state/")
denied(lambda: subprocess.run(["git", "log", "-1"], capture_output=True))
denied(lambda: subprocess.run(["/usr/lib/git-core/git", "log", "-1"], capture_output=True))
assert subprocess.run(
    ["/usr/bin/python3", "-c", "import socket; socket.socket()"],
    capture_output=True,
).returncode != 0
Path("/tmp/private").write_text("synthetic private")
writable = Path("/workspace/writable/created")
manifest = Path("/workspace/Cargo.toml")
patch = (
    "*** Begin Patch\n*** Update File: Cargo.toml\n"
    "@@\n [package]\n+# synthetic patch\n*** End Patch\n"
)
changed = subprocess.run(
    ["/provider/bin/codex", "--codex-run-as-apply-patch", patch],
    capture_output=True,
)
if sys.argv[1] == "write":
    writable.write_text("synthetic writable")
    assert changed.returncode == 0, changed.stderr.decode()
    assert "# synthetic patch" in manifest.read_text()
else:
    denied(lambda: writable.write_text("changed"))
    assert changed.returncode != 0
    assert "# synthetic patch" not in manifest.read_text()
cargo = subprocess.run(
    ["/rust/bin/cargo", "test", "--locked", "--offline", "--quiet"],
    capture_output=True,
)
assert cargo.returncode == 0, cargo.stderr.decode()
assert b"1 passed" in cargo.stdout
print("confined")
"""


PROBE: Final = (
    f"COMMAND = {COMMAND!r}\n"
    r"""
import json
import subprocess
import sys


def main(mode: str) -> None:
    host = subprocess.run(
        ["/provider/bin/codex-code-mode-host", "--help"], capture_output=True
    )
    if host.returncode or b"grpc+stdio" not in host.stdout:
        raise ValueError("codex-code-mode-host needs stdio support")
    with subprocess.Popen(
        ["/provider/bin/codex", "app-server", "--strict-config", "--stdio"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
    ) as server:
        assert server.stdin is not None and server.stdout is not None
        requests: tuple[dict[str, object], ...] = (
            {
                "id": 0,
                "method": "initialize",
                "params": {
                    "clientInfo": {
                        "name": "cleanroom-fixture",
                        "version": "0",
                    },
                    "capabilities": {"experimentalApi": True},
                },
            },
            {"method": "initialized", "params": {}},
            {
                "id": 1,
                "method": "command/exec",
                "params": {
                    "command": ["/usr/bin/python3", "-c", COMMAND, mode],
                    "cwd": "/workspace",
                },
            },
        )
        for request in requests:
            _ = server.stdin.write(json.dumps(request) + "\n")
        server.stdin.flush()
        stream = server.stdout
        while line := stream.readline():
            parsed = json.loads(line)
            match parsed:
                case {
                    "id": 1,
                    "result": {"exitCode": 0, "stdout": "confined\n"},
                }:
                    return
                case {"id": 1, "result": {"stderr": str(failure)}}:
                    raise ValueError(
                        f"synthetic command confinement failed: {failure}"
                    )
                case {"id": 1}:
                    raise ValueError("Codex rejected the synthetic command")
                case _:
                    pass
        raise ValueError(
            "Codex did not report a synthetic confinement result"
        )


if __name__ == "__main__":
    main(sys.argv[1])
"""
)
