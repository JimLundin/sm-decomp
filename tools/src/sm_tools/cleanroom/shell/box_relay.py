import json
import os
import re
import sys
import tarfile
import tomllib
from dataclasses import replace
from http.client import HTTPConnection, HTTPResponse, HTTPSConnection
from http.server import BaseHTTPRequestHandler
from io import BytesIO
from os import _exit, getppid, kill, umask
from pathlib import Path
from socketserver import ThreadingUnixStreamServer
from subprocess import DEVNULL, run
from tarfile import DIRTYPE, SYMTYPE, USTAR_FORMAT, TarInfo
from threading import Lock, Thread
from time import monotonic, sleep, strftime
from tomllib import TOMLDecodeError
from typing import Final, cast, final, override
lazy from collections.abc import Mapping, Sequence

import msgspec
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSet,
)
from std.record import record

from sm_tools.cleanroom.core.box_relay import (
    API_KEY,
    HELPER_SECONDS,
    MAX_BODY,
    NAME,
    OK,
    SCAN_BYTES,
    SCAN_TARGET,
    USAGE,
    Auth,
    ScanAnswer,
    ScanFile,
    ScanReply,
    ScanSession,
    Upstream,
    admitted,
    allowed_target,
    base_prefix,
    box_env,
    charge,
    checked_answers,
    credential_headers,
    custom_headers,
    explicit_length,
    folded,
    forwarded,
    hit_line_prefixes,
    kept_line,
    layer_id,
    relayed_response_headers,
    scan_reply,
    upstream,
    with_credential,
)

MEMBERS: Final = FrozenOrderedSet((
    "model",
    "messages",
    "system",
    "tools",
    "tool_choice",
    "metadata",
    "max_tokens",
    "thinking",
    "context_management",
    "output_config",
    "stream",
    "temperature",
    "top_p",
    "top_k",
    "stop_sequences",
))
BLOCKS: Final = FrozenOrderedSet((
    "text",
    "image",
    "tool_use",
    "tool_result",
    "thinking",
    "redacted_thinking",
))
RESULT_BLOCKS: Final = FrozenOrderedSet(("text", "image"))
SYSTEM_BLOCKS: Final = FrozenOrderedSet(("text",))
SCAN_ANSWER: Final = re.compile(
    r"(\S+)\t([0-9]+)\t([0-9]+(?:,[0-9]+)*)?\t([0-9]+)"
)
ROOT_FOLDERS: Final = FrozenList(("usr", "etc", "tmp", "dev", "proc", "sys"))
USR_MERGED: Final = FrozenList(("bin", "lib", "lib64", "sbin"))
SHARED_TMP: Final = 0o1777
FOLDER_MODE: Final = 0o755
OWNER_ONLY: Final = 0o077
CHUNK: Final = 65536
UPSTREAM_SECONDS: Final = 600
SCANNER_SECONDS: Final = 300
PARENT_POLL_SECONDS: Final = 1


@final
@record
class ScanCommand:
    exe: str
    repo: str
    model: str


def scan_files(body: bytes) -> FrozenList[ScanFile] | None:
    try:
        request = tomllib.loads(body.decode("utf-8"))
        rows = msgspec.convert(
            request.get("file"), type=list[dict[str, object]], strict=True
        )
        if FrozenList(request) != FrozenList(("file",)) or any(
            sorted(row) != ["head", "path"] for row in rows
        ):
            return None
        files = msgspec.convert(rows, type=list[ScanFile], strict=True)
    except UnicodeDecodeError, TOMLDecodeError, msgspec.ValidationError:
        return None
    return FrozenList(files)


def scan_answer(line: str) -> ScanAnswer | None:
    if not (found := SCAN_ANSWER.fullmatch(line)):
        return None
    return ScanAnswer(
        path=found.group(1),
        hits=found.group(2),
        lines=found.group(3) or "",
        new_bytes=int(found.group(4)),
    )


def scanner_answers(stdout: bytes) -> FrozenList[ScanAnswer] | None:
    answers = FrozenList(
        scan_answer(line)
        for line in stdout.decode("utf-8", "replace").splitlines()
    )
    if None in answers:
        return None
    return FrozenList(answer for answer in answers if answer is not None)


class RepeatedMemberError(ValueError):
    def __init__(self, member: str) -> None:
        super().__init__(member)
        self.member: str = member


def unique(
    pairs: Sequence[tuple[str, object]],
) -> FrozenOrderedDict[str, object]:
    keys = FrozenList(key for key, _ in pairs)
    repeated = next((key for key in keys if keys.count(key) > 1), None)
    if repeated is not None:
        raise RepeatedMemberError(repeated)
    return FrozenOrderedDict(pairs)


def request_of(body: bytes) -> Mapping[str, object] | str:
    try:
        value = cast("object", json.loads(body, object_pairs_hook=unique))
    except RepeatedMemberError as repeated:
        return f"the repeated member {repeated.member!r}"
    except ValueError:
        return "a body that is not JSON"
    match value:
        case FrozenOrderedDict():
            request = cast("FrozenOrderedDict[str, object]", value)
        case _:
            return "a body that is not a JSON object"
    extra = min((key for key in request if key not in MEMBERS), default=None)
    if extra is not None:
        return f"the request member {extra!r}"
    return request


def image_inline(value: object) -> bool:
    try:
        source = msgspec.convert(value, type=dict[str, object], strict=True)
    except msgspec.ValidationError:
        return False
    return source.get("type") == "base64"


def block_refusal(item: object, *, allowed: OrderedSet[str]) -> str | None:
    try:
        block = msgspec.convert(item, type=dict[str, object], strict=True)
    except msgspec.ValidationError:
        return "the content block None"
    kind = block.get("type")
    if not isinstance(kind, str) or kind not in allowed:
        return f"the content block {kind!r}"
    if kind == "image" and not image_inline(block.get("source")):
        return "an image that is not inline"
    content = block.get("content")
    if kind != "tool_result" or isinstance(content, str) or content is None:
        return None
    return blocks_refusal(content, allowed=RESULT_BLOCKS)


def blocks_refusal(value: object, *, allowed: OrderedSet[str]) -> str | None:
    try:
        blocks = msgspec.convert(value, type=list[object], strict=True)
    except msgspec.ValidationError:
        return "content that is not a list"
    return next(
        (
            why
            for item in blocks
            if (why := block_refusal(item, allowed=allowed))
        ),
        None,
    )


def tools_refusal(value: object) -> str | None:
    try:
        tools = msgspec.convert(value, type=list[object], strict=True)
    except msgspec.ValidationError:
        return "tools that are not a list"
    for item in tools:
        try:
            tool = msgspec.convert(item, type=dict[str, object], strict=True)
        except msgspec.ValidationError:
            return "the tool type None"
        kind = tool.get("type", "custom")
        if kind != "custom":
            return f"the tool type {kind!r}"
    return None


def messages_refusal(value: object) -> str | None:
    try:
        messages = msgspec.convert(value, type=list[object], strict=True)
    except msgspec.ValidationError:
        return "messages that are not a list"
    for item in messages:
        try:
            message = msgspec.convert(item, type=dict[str, object], strict=True)
        except msgspec.ValidationError:
            return "content that is not a list"
        content = message.get("content")
        if not isinstance(content, str) and (
            why := blocks_refusal(content, allowed=BLOCKS)
        ):
            return why
    return None


def refusal(body: bytes) -> str | None:
    request = request_of(body)
    if isinstance(request, str):
        return request
    if why := tools_refusal(request.get("tools", ())):
        return why
    system = request.get("system")
    if (
        not isinstance(system, str)
        and system is not None
        and (why := blocks_refusal(system, allowed=SYSTEM_BLOCKS))
    ):
        return why
    return messages_refusal(request.get("messages", ()))


@final
class Scanner:
    def __init__(self, scan: ScanCommand, *, lane: str) -> None:
        self.exe: str = scan.exe
        self.repo: str = scan.repo
        self.lane: str = lane
        self.log: Path = Path(lane, "scan.log")
        self.hit_lines_for: FrozenList[str] = hit_line_prefixes(scan.model)
        self.lock: Lock = Lock()
        self.session: ScanSession = ScanSession()

    def answer(self, body: bytes) -> ScanReply:
        with self.lock:
            self.session = replace(self.session, calls=self.session.calls + 1)
            call = self.session.calls
        files = admitted(call, files=scan_files(body))
        if isinstance(files, ScanReply):
            return self.noted(files)
        done = run(
            (self.exe, "--relay-names", self.lane),
            cwd=self.repo,
            input=body,
            capture_output=True,
            timeout=SCANNER_SECONDS,
            check=False,
        )
        answered = checked_answers(
            call,
            files=files,
            returncode=done.returncode,
            answers=scanner_answers(done.stdout),
            stderr=done.stderr.decode("utf-8", "replace")[:200],
        )
        if isinstance(answered, ScanReply):
            return self.noted(answered)
        with self.lock:
            charged = charge(self.session, answered=answered)
            self.session = charged.session
        return self.noted(
            scan_reply(
                call,
                answered=answered,
                body_bytes=len(body),
                charged=charged,
                hit_lines_for=self.hit_lines_for,
            )
        )

    def noted(self, reply: ScanReply) -> ScanReply:
        stamp = strftime("%Y-%m-%dT%H:%M:%S")
        with self.lock, self.log.open("a", encoding="utf-8") as log:
            _ = log.write(f"{stamp} {reply.note}\n")
        return reply


@final
class Credential:
    def __init__(self, auth: Auth) -> None:
        self.auth: Auth = auth
        self.custom: FrozenOrderedDict[str, str] = custom_headers(auth.env)
        self.lock: Lock = Lock()
        self.value: str = ""
        self.at: float = 0.0

    def headers(self) -> FrozenOrderedDict[str, str]:
        helper = self.auth.helper
        return credential_headers(
            self.custom,
            env=self.auth.env,
            helper_value=self.helper_value(helper) if helper else None,
        )

    def helper_value(self, helper: str) -> str:
        with self.lock:
            if monotonic() - self.at > HELPER_SECONDS or not self.value:
                self.value = run(
                    helper,
                    shell=True,
                    check=True,
                    text=True,
                    capture_output=True,
                ).stdout.strip()
                self.at = monotonic()
            return self.value


@final
@record
class Relay:
    base: Upstream
    credential: Credential
    scanner: Scanner | None

    @property
    def prefix(self) -> FrozenList[str]:
        return base_prefix(self.base)

    def connection(self) -> HTTPConnection:
        kind = (
            HTTPSConnection if self.base.scheme == "https" else HTTPConnection
        )
        return kind(self.base.host, self.base.port, timeout=UPSTREAM_SECONDS)


def logged(text: str) -> None:
    _ = sys.stderr.write(f"{NAME}: {text}\n")


@final
class RelayHandler(BaseHTTPRequestHandler):
    protocol_version: str = "HTTP/1.1"

    @override
    def log_message(self, format: str, *args: object) -> None:
        first, second, *_ = (*args, "", "")
        path, _, _ = str(first).partition("?")
        logged(f"{path} {second}")

    @override
    def address_string(self) -> str:
        return "box"

    def relay(self) -> None:
        self.close_connection: bool = True
        match self.server:
            case Server(relay=settings):
                self.relayed(settings)
            case _:
                self.send_error(500, "not the relay's server")

    def do_GET(self) -> None:
        self.relay()

    def do_POST(self) -> None:
        self.relay()

    def do_PUT(self) -> None:
        self.relay()

    def do_DELETE(self) -> None:
        self.relay()

    def do_PATCH(self) -> None:
        self.relay()

    def do_HEAD(self) -> None:
        self.relay()

    def do_OPTIONS(self) -> None:
        self.relay()

    def do_TRACE(self) -> None:
        self.relay()

    def do_CONNECT(self) -> None:
        self.relay()

    def relayed(self, relay: Relay) -> None:
        headers = FrozenList(self.headers.items())
        if folded(headers):
            self.send_error(400, "a folded header")
            return
        if relay.scanner and self.path == SCAN_TARGET:
            self.scan(relay.scanner, headers=headers)
            return
        if self.command != "POST":
            self.send_error(405, "not a method of the API")
            return
        target = allowed_target(self.path, prefix=relay.prefix)
        if target is None:
            self.send_error(403, "outside the API")
            return
        length = explicit_length(headers, limit=MAX_BODY)
        if length is None:
            self.send_error(400, "a body of an explicit length only")
            return
        body = self.rfile.read(length) if length else b""
        if why := refusal(body):
            logged(f"refused {why}")
            self.send_error(403, f"the relay refuses {why}")
            return
        self.forward(relay, target=target, headers=headers, body=body)

    def forward(
        self,
        relay: Relay,
        *,
        target: str,
        headers: Sequence[tuple[str, str]],
        body: bytes,
    ) -> None:
        passed = forwarded(headers)
        if passed.unlisted_betas:
            logged(f"dropped betas {', '.join(passed.unlisted_betas)}")
        if passed.dropped:
            logged(f"dropped headers {', '.join(passed.dropped)}")
        sent = with_credential(
            passed.headers, credential=relay.credential.headers()
        )
        upstream_connection = relay.connection()
        try:
            self.exchange(
                relay,
                upstream_connection=upstream_connection,
                target=target,
                sent=sent,
                body=body,
            )
        except BrokenPipeError, ConnectionResetError:
            pass
        finally:
            upstream_connection.close()

    def exchange(
        self,
        relay: Relay,
        *,
        upstream_connection: HTTPConnection,
        target: str,
        sent: Mapping[str, str],
        body: bytes,
    ) -> None:
        upstream_connection.putrequest(
            self.command, target, skip_host=True, skip_accept_encoding=True
        )
        upstream_connection.putheader("Host", relay.base.netloc)
        for key, value in sent.items():
            upstream_connection.putheader(key, value)
        if self.command == "POST" or body:
            upstream_connection.putheader("Content-Length", str(len(body)))
        upstream_connection.endheaders(body or None)
        self.stream(upstream_connection.getresponse())

    def stream(self, response: HTTPResponse) -> None:
        self.send_response(response.status, response.reason)
        for key, value in relayed_response_headers(response.getheaders()):
            self.send_header(key, value)
        self.send_header("transfer-encoding", "chunked")
        self.send_header("connection", "close")
        self.end_headers()
        while chunk := response.read1(CHUNK):
            _ = self.wfile.write(b"%x\r\n%s\r\n" % (len(chunk), chunk))
            self.wfile.flush()
        _ = self.wfile.write(b"0\r\n\r\n")

    def scan(
        self, scanner: Scanner, *, headers: Sequence[tuple[str, str]]
    ) -> None:
        length = explicit_length(headers, limit=SCAN_BYTES)
        if self.command != "POST" or length is None:
            self.send_error(
                400, "a POST of a scan request of an explicit length only"
            )
            return
        reply = scanner.answer(self.rfile.read(length))
        if reply.status != OK:
            self.send_error(reply.status, reply.text)
            return
        data = reply.text.encode()
        self.send_response(OK)
        self.send_header("content-type", "text/plain; charset=utf-8")
        self.send_header("content-length", str(len(data)))
        self.send_header("connection", "close")
        self.end_headers()
        _ = self.wfile.write(data)


@final
class Server(ThreadingUnixStreamServer):
    daemon_threads: bool = True

    def __init__(self, sock_path: str, *, relay: Relay) -> None:
        super().__init__(sock_path, RelayHandler)
        self.relay: Final = relay


def auth_of(settings: object, *, process_key: str | None) -> Auth | str:
    try:
        wire = msgspec.convert(settings, type=dict[str, object], strict=True)
    except msgspec.ValidationError:
        return f"{NAME}: AUTH is not a JSON object"
    try:
        env = msgspec.convert(
            wire.get("env", FrozenOrderedDict[str, object]()),
            type=dict[str, object],
            strict=True,
        )
    except msgspec.ValidationError:
        return f"{NAME}: AUTH's env is not an object"
    helper = wire.get("apiKeyHelper")
    if helper is not None and not isinstance(helper, str):
        return f"{NAME}: AUTH's apiKeyHelper is not a string"
    lines = FrozenOrderedDict((key, str(value)) for key, value in env.items())
    fallback = (
        FrozenOrderedDict({API_KEY: process_key})
        if process_key and API_KEY not in lines
        else FrozenOrderedDict[str, str]()
    )
    return Auth(env=lines | fallback, helper=helper)


def load_auth(path: str) -> Auth | str:
    text = sys.stdin.read() if path == "-" else Path(path).read_text("utf-8")
    settings = cast("object", json.loads(text))
    return auth_of(settings, process_key=os.environ.get(API_KEY))


def relay_for(
    auth: Auth, *, sock_path: str, scan: ScanCommand | None
) -> Relay | str:
    lane = str(Path(sock_path).absolute().parent)
    scanner = Scanner(scan, lane=lane) if scan else None
    base = upstream(auth.env)
    if isinstance(base, str):
        return base
    return Relay(base=base, credential=Credential(auth), scanner=scanner)


def relay_server(sock_path: str, *, relay: Relay) -> Server:
    path = Path(sock_path)
    if path.exists():
        path.unlink()
    old = umask(OWNER_ONLY)
    try:
        return Server(sock_path, relay=relay)
    finally:
        _ = umask(old)


def orphaned(parent: int) -> bool:
    try:
        kill(parent, 0)
    except OSError:
        return True
    return getppid() != parent


def watch_parent(parent: int) -> None:
    while not orphaned(parent):
        sleep(PARENT_POLL_SECONDS)
    _exit(0)


def serve(
    sock_path: str,
    *,
    auth_path: str,
    parent: int | None,
    scan: ScanCommand | None,
) -> int:
    auth = load_auth(auth_path)
    relay = (
        auth
        if isinstance(auth, str)
        else relay_for(auth, sock_path=sock_path, scan=scan)
    )
    if isinstance(relay, str):
        print(relay, file=sys.stderr)
        return 1
    if parent is not None:
        Thread(target=watch_parent, args=(parent,), daemon=True).start()
    with relay_server(sock_path, relay=relay) as server:
        print(f"{NAME}: ready", file=sys.stderr, flush=True)
        server.serve_forever()
    return 0


def env(auth_path: str, *, port: int) -> int:
    auth = load_auth(auth_path)
    base = auth if isinstance(auth, str) else upstream(auth.env)
    if isinstance(base, str) or isinstance(auth, str):
        print(base, file=sys.stderr)
        return 1
    boxed = box_env(auth, base=base, port=port)
    if boxed.kept:
        print(kept_line(boxed.kept), file=sys.stderr)
    if boxed.refusal is not None:
        print(boxed.refusal, file=sys.stderr)
        return 1
    for key, value in boxed.lines.items():
        print(f"{key}={value}")
    return 0


def root_tar() -> bytes:
    data = BytesIO()
    with tarfile.open(fileobj=data, mode="w", format=USTAR_FORMAT) as tar:
        for folder in ROOT_FOLDERS:
            info = TarInfo(folder)
            info.type = DIRTYPE
            mode = SHARED_TMP if folder == "tmp" else FOLDER_MODE
            tar.addfile(info.replace(mode=mode))
        for link in USR_MERGED:
            info = TarInfo(link)
            info.type = SYMTYPE
            tar.addfile(info.replace(linkname=f"usr/{link}"))
    return data.getvalue()


def root_image_matches(inspected: str, *, layer: str) -> bool:
    layers, _, config = inspected.partition("\n")
    settings = cast("object", json.loads(config or "null"))
    raw_layers = cast("object", json.loads(layers or "null"))
    try:
        root_layers = msgspec.convert(raw_layers, type=list[str], strict=True)
        if not settings:
            return root_layers == [layer]
        values = msgspec.convert(settings, type=dict[str, object], strict=True)
    except msgspec.ValidationError:
        return False
    return root_layers == [layer] and not any(values.values())


def image_ok(name: str, *, layer: str) -> bool:
    seen = run(
        (
            "docker",
            "image",
            "inspect",
            "--format",
            "{{json .RootFS.Layers}}\n{{json .Config}}",
            name,
        ),
        capture_output=True,
        text=True,
        check=False,
    )
    return seen.returncode == 0 and root_image_matches(seen.stdout, layer=layer)


def image(name: str) -> int:
    tar = root_tar()
    layer = layer_id(tar)
    if image_ok(name, layer=layer):
        return 0
    made = run(
        ("docker", "import", "-", name), input=tar, stdout=DEVNULL, check=False
    ).returncode
    if image_ok(name, layer=layer):
        return 0
    return made or 1


def command(arguments: Sequence[str]) -> int:
    match FrozenList(arguments):
        case [*args, "--scan", scanner, repo, model]:
            return chosen(
                FrozenList(args),
                scan=ScanCommand(exe=scanner, repo=repo, model=model),
            )
        case args:
            return chosen(args, scan=None)


def chosen(args: Sequence[str], *, scan: ScanCommand | None) -> int:
    match FrozenList(args):
        case ["serve", sock_path, auth_path]:
            return serve(sock_path, auth_path=auth_path, parent=None, scan=scan)
        case ["serve", sock_path, auth_path, parent]:
            return serve(
                sock_path, auth_path=auth_path, parent=int(parent), scan=scan
            )
        case ["env", auth_path, port]:
            return env(auth_path, port=int(port))
        case ["image", name]:
            return image(name)
        case _:
            print(USAGE, file=sys.stderr)
            return 2


def main() -> int:
    return command(FrozenList(sys.argv[1:]))


if __name__ == "__main__":
    sys.exit(main())
