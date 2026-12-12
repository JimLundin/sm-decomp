import sys
from collections.abc import Sequence
from contextlib import suppress
from functools import partial
from socket import (
    AF_INET,
    AF_UNIX,
    SHUT_RDWR,
    SO_REUSEADDR,
    SOCK_STREAM,
    SOL_SOCKET,
    socket,
)
from subprocess import Popen, TimeoutExpired
from threading import Thread
from typing import Final, cast

USAGE: Final = """usage: box.py box PORT SOCKET SECONDS -- ARGV

The first process of `cleanroom run`'s box, run by the host's python3 inside the box, which
has no network and only the standard library. Listens on 127.0.0.1:PORT, forwards each
connection to the relay's Unix SOCKET, runs ARGV, stops it after SECONDS and exits with its
status."""

LOOPBACK: Final = "127.0.0.1"
BACKLOG: Final = 64
CHUNK: Final = 65536
DEADLINE_PASSED: Final = 124


def pump(source: socket, *, sink: socket) -> None:
    try:
        while data := source.recv(CHUNK):
            sink.sendall(data)
    except OSError:
        pass
    finally:
        for end in (source, sink):
            with suppress(OSError):
                end.shutdown(SHUT_RDWR)


def listening(port: int) -> socket:
    listener = socket(AF_INET, SOCK_STREAM)
    listener.setsockopt(SOL_SOCKET, SO_REUSEADDR, 1)
    listener.bind((LOOPBACK, port))
    listener.listen(BACKLOG)
    return listener


def relay_for(client: socket, *, sock_path: str) -> socket | None:
    relay = socket(AF_UNIX, SOCK_STREAM)
    try:
        relay.connect(sock_path)
    except OSError:
        client.close()
        return None
    return relay


def bridge(client: socket, *, relay: socket | None) -> None:
    if relay is None:
        return
    for source, sink in ((client, relay), (relay, client)):
        Thread(target=partial(pump, source, sink=sink), daemon=True).start()


def forward(listener: socket, *, sock_path: str) -> None:
    while True:
        client, _ = cast("tuple[socket, object]", listener.accept())
        bridge(client, relay=relay_for(client, sock_path=sock_path))


def box(
    argv: Sequence[str], *, port: int, sock_path: str, seconds: float
) -> int:
    listener = listening(port)
    Thread(
        target=partial(forward, listener, sock_path=sock_path), daemon=True
    ).start()
    child = Popen(argv)
    try:
        return child.wait(timeout=seconds)
    except TimeoutExpired:
        print(
            f"box_relay: the session passed its {seconds:g} s deadline; stopped",
            file=sys.stderr,
        )
        child.kill()
        _ = child.wait()
        return DEADLINE_PASSED


def main() -> int:
    match sys.argv[1:]:
        case ["box", port, sock_path, seconds, "--", command, *arguments]:
            return box(
                (command, *arguments),
                port=int(port),
                sock_path=sock_path,
                seconds=float(seconds),
            )
        case _:
            print(USAGE, file=sys.stderr)
            return 2


if __name__ == "__main__":
    sys.exit(main())
