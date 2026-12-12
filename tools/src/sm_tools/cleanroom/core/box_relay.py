import re
from dataclasses import field
from hashlib import sha256
from json import dumps
from typing import Final, final
from urllib.parse import urlsplit
lazy from collections.abc import Mapping, Sequence

from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record

USAGE: Final = """The API path out of `cleanroom run`'s box.

The box (a container with no network) holds no credential. Its CLI talks plain HTTP to
127.0.0.1 inside the box; the box's first process forwards each connection there to a Unix
socket mounted from the export's lane folder, where `serve`, outside the box, adds the real
credential and sends the request on to the API over TLS. So the key never enters the box, and
the API is the one place the box can reach.

What passes is an allow-list, since the box chooses every byte it sends: a POST of
`v1/messages` or `v1/messages/count_tokens` under the base URL's path, with no query but
`beta=true`, whose body is a JSON object of the members a coding session sends. Its tools are
the session's own, run in the box; a server tool is refused, as is an MCP server or a
container. Its content blocks are text, inline images, tool calls, tool results and thinking;
a document, a file, a container upload or an image by URL or file id is refused. So the API
runs nothing and fetches nothing for the box. The request goes to the configured host with
its own Host header and only the headers a client of the API sends (content type, accept,
user agent, anthropic-*, x-stainless-*, x-claude-*, x-app), and anthropic-beta keeps only the
betas Claude Code 2.1.331 sent from the box, since a beta is how a request turns on a server
feature. A body whose object repeats a member and a folded header are refused, since the API
could read either otherwise than the relay does.

  serve SOCKET AUTH [PARENT] [--scan SCANNER REPO MODEL]
                              outside: AUTH (a file, or - for stdin, so it touches no disk) is an
                              object of Claude Code's top-level settings members (apiKeyHelper,
                              env); this process's ANTHROPIC_API_KEY counts too.
                              It exits when PARENT (a PID) does. With --scan it answers a POST of
                              /cleanroom/scan itself, never forwarding it: `SCANNER --relay-names LANE`
                              runs in REPO on the request, with LANE the folder of SOCKET, and the
                              box gets each file's hit count alone, never the lexicon's words, and
                              the first SCAN_LINES hit lines of a file under MODEL's src/ or
                              tests/. A request holds each file's path and head; the scanner reads
                              its start from the lane's baseline of the export's first commit and
                              reports the bytes of the head's lines the start doesn't hold. A call
                              may cost at most SCAN_CALL_BYTES of those and SCAN_FILES files, and a
                              session SCAN_SESSION_BYTES and SCAN_SESSION_FILES over at most
                              SCAN_CALLS calls; a file asked about again as it was costs nothing.
                              It logs each call and the session's total in scan.log in LANE.
  env AUTH PORT               prints the environment the session gets instead, a KEY=VALUE a
                              line: the box's base URL, a placeholder credential and the model
                              and CLAUDE_CODE_DISABLE_* lines; the other ANTHROPIC_* lines
                              (custom headers among them) stay with the relay.
  image NAME                  makes the box's root image NAME unless docker's NAME is exactly
                              it: one layer holding the folders the mounts go in and the
                              /usr-merged symlinks and an empty configuration, made here, so no
                              registry is reached."""

NAME: Final = "box_relay"
DEFAULT_BASE: Final = "https://api.anthropic.com"
BASE_URL: Final = "ANTHROPIC_BASE_URL"
API_KEY: Final = "ANTHROPIC_API_KEY"
BEARER_SETTING: Final = "ANTHROPIC_AUTH_TOKEN"
CUSTOM_HEADERS: Final = "ANTHROPIC_CUSTOM_HEADERS"
PLACEHOLDER_KEY: Final = "cleanroom-relay"
CREDENTIALS: Final = FrozenList((API_KEY, BEARER_SETTING))
SETTINGS_THE_BOX_GETS: Final = re.compile(
    r"(ANTHROPIC_(MODEL|SMALL_FAST_MODEL|DEFAULT_[A-Z]+_MODEL)|CLAUDE_CODE_DISABLE_[A-Z_]+)"
)
CLIENT_HEADERS: Final = re.compile(
    r"(content-type|accept|accept-encoding|accept-language|user-agent|x-app|anthropic-[a-z0-9-]+|x-stainless-[a-z0-9-]+|x-claude-[a-z0-9-]+)"
)
REPLACED_HEADERS: Final = FrozenOrderedSet((
    "host",
    "content-length",
    "connection",
    "authorization",
    "x-api-key",
))
HOP_BY_HOP: Final = FrozenOrderedSet((
    "connection",
    "keep-alive",
    "transfer-encoding",
    "content-length",
))
BETA: Final = "anthropic-beta"
ENDPOINTS: Final = FrozenList((
    FrozenList(("v1", "messages")),
    FrozenList(("v1", "messages", "count_tokens")),
))
QUERIES: Final = FrozenList(("", "beta=true"))
CLI_BETAS: Final = FrozenOrderedSet((
    "claude-code-20250219",
    "interleaved-thinking-2025-05-14",
    "context-management-2025-06-27",
    "per-turn-control-2026-07-01",
    "mid-conversation-tool-changes-2026-07-01",
    "thinking-token-count-2026-05-13",
    "effort-2025-11-24",
    "thinking-display-updates-2026-08-18",
))
HELPER_SECONDS: Final = 300
MAX_BODY: Final = 64 << 20
SCAN_TARGET: Final = "/cleanroom/scan"
SCAN_CALLS: Final = 100
SCAN_BYTES: Final = 4 << 20
SCAN_CALL_BYTES: Final = 256 << 10
SCAN_SESSION_BYTES: Final = 2 << 20
SCAN_FILES: Final = 64
SCAN_SESSION_FILES: Final = 1024
SCAN_LINES: Final = 200
SCAN_PATH: Final = re.compile(r"crates/clean/[A-Za-z0-9_./-]+")
SCANNER_EXITS: Final = FrozenOrderedSet((0, 1))
OK: Final = 200
BAD_REQUEST: Final = 400
TOO_LARGE: Final = 413
TOO_MANY: Final = 429
FAILED: Final = 500


@final
@record
class ScanFile:
    path: str
    head: str


@final
@record
class ScanAnswer:
    path: str
    hits: str
    lines: str
    new_bytes: int


@final
@record
class Answered:
    file: ScanFile
    answer: ScanAnswer


@final
@record
class ScanSession:
    calls: int = 0
    spent: int = 0
    files: int = 0
    answered: FrozenOrderedSet[str] = field(
        default_factory=FrozenOrderedSet[str]
    )


@final
@record
class Charge:
    session: ScanSession
    cost: int
    spent: int
    counted: int
    fresh: int


@final
@record
class ScanReply:
    status: int
    text: str
    note: str


@final
@record
class Auth:
    env: FrozenOrderedDict[str, str]
    helper: str | None


@final
@record
class Upstream:
    scheme: str
    host: str
    port: int | None
    netloc: str
    path: str


@final
@record
class BoxEnv:
    lines: FrozenOrderedDict[str, str]
    kept: FrozenList[str]
    refusal: str | None


@final
@record
class Forwarded:
    headers: FrozenOrderedDict[str, str]
    unlisted_betas: FrozenList[str]
    dropped: FrozenList[str]


def scan_paths_valid(files: Sequence[ScanFile]) -> bool:
    return all(
        SCAN_PATH.fullmatch(file.path) and ".." not in file.path.split("/")
        for file in files
    )


def asked(file: ScanFile) -> str:
    return sha256(dumps((file.path, file.head)).encode()).hexdigest()


def hit_line_prefixes(model: str) -> FrozenList[str]:
    root = model.rstrip("/")
    return FrozenList((f"{root}/src/", f"{root}/tests/"))


def admitted(
    call: int, *, files: Sequence[ScanFile] | None
) -> Sequence[ScanFile] | ScanReply:
    if call > SCAN_CALLS:
        return ScanReply(
            status=TOO_MANY,
            text=f"the scan answers {SCAN_CALLS} calls a session",
            note=f"call {call}: refused, over {SCAN_CALLS} a session",
        )
    if files is None or not scan_paths_valid(files):
        return ScanReply(
            status=BAD_REQUEST,
            text="not a scan request",
            note=f"call {call}: refused, not a scan request",
        )
    if len(files) > SCAN_FILES:
        return ScanReply(
            status=TOO_LARGE,
            text=f"a scan call holds at most {SCAN_FILES} files",
            note=f"call {call}: refused, {len(files)} files, over {SCAN_FILES} a call",
        )
    return files


def checked_answers(
    call: int,
    *,
    files: Sequence[ScanFile],
    returncode: int,
    answers: Sequence[ScanAnswer] | None,
    stderr: str,
) -> FrozenList[Answered] | ScanReply:
    paths = FrozenList(file.path for file in files)
    if (
        returncode not in SCANNER_EXITS
        or answers is None
        or FrozenList(answer.path for answer in answers) != paths
    ):
        return ScanReply(
            status=FAILED,
            text="the scan failed",
            note=f"call {call}: the scanner failed: {stderr}",
        )
    return FrozenList(
        Answered(file=file, answer=answer)
        for number, file in enumerate(files)
        for answer in answers[number : number + 1]
    )


def charge(session: ScanSession, *, answered: Sequence[Answered]) -> Charge:
    fresh = FrozenList(
        pair for pair in answered if asked(pair.file) not in session.answered
    )
    cost = sum(pair.answer.new_bytes for pair in fresh)
    spent = session.spent + cost
    counted = session.files + len(fresh)
    within = (
        cost <= SCAN_CALL_BYTES
        and spent <= SCAN_SESSION_BYTES
        and counted <= SCAN_SESSION_FILES
    )
    after = (
        ScanSession(
            calls=session.calls,
            spent=spent,
            files=counted,
            answered=session.answered
            | FrozenOrderedSet(asked(pair.file) for pair in fresh),
        )
        if within
        else session
    )
    return Charge(
        session=after, cost=cost, spent=spent, counted=counted, fresh=len(fresh)
    )


def hit_lines(pair: Answered) -> str:
    text = pair.file.head.splitlines()
    hit = "\n".join(
        f"    {n}: {''.join(text[int(n) - 1 : int(n)]) if int(n) > 0 else ''}"
        for n in pair.answer.lines.split(",")
        if n
    )
    return f"  {pair.file.path}: {pair.answer.hits} hits\n{hit}"


def over_budget(call: int, *, charged: Charge) -> ScanReply | None:
    if charged.cost > SCAN_CALL_BYTES:
        return ScanReply(
            status=TOO_LARGE,
            text=f"a scan call holds at most {SCAN_CALL_BYTES} bytes of new lines",
            note=f"call {call}: refused, {charged.cost} new bytes, over {SCAN_CALL_BYTES} a call",
        )
    if charged.spent > SCAN_SESSION_BYTES:
        return ScanReply(
            status=TOO_MANY,
            text=f"the scan reads {SCAN_SESSION_BYTES} bytes of new lines a session",
            note=f"call {call}: refused, {charged.cost} new bytes, over {SCAN_SESSION_BYTES} a session",
        )
    if charged.counted > SCAN_SESSION_FILES:
        return ScanReply(
            status=TOO_MANY,
            text=f"the scan reads {SCAN_SESSION_FILES} new files a session",
            note=f"call {call}: refused, {charged.fresh} new files, over {SCAN_SESSION_FILES} a session",
        )
    return None


def reported_lines(
    pair: Answered, *, hit_lines_for: Sequence[str]
) -> Sequence[str]:
    shown = pair.answer.lines and any(
        pair.file.path.startswith(prefix) for prefix in hit_lines_for
    )
    return pair.answer.lines.split(",")[:SCAN_LINES] if shown else ()


def scan_reply(
    call: int,
    *,
    answered: Sequence[Answered],
    body_bytes: int,
    charged: Charge,
    hit_lines_for: Sequence[str],
) -> ScanReply:
    if refused := over_budget(call, charged=charged):
        return refused
    summary = f"call {call}: {len(answered)} files, {body_bytes} bytes, {charged.cost} new, {charged.spent} new this session"
    reply = "".join(
        f"{pair.answer.path}\t{pair.answer.hits}\t{','.join(reported_lines(pair, hit_lines_for=hit_lines_for))}\n"
        for pair in answered
    )
    note = "\n".join((
        summary,
        *(hit_lines(pair) for pair in answered if pair.answer.hits != "0"),
    ))
    return ScanReply(status=OK, text=reply, note=note)


def upstream(env: Mapping[str, str]) -> Upstream | str:
    url = urlsplit(env.get(BASE_URL, DEFAULT_BASE))
    extras = (url.query, url.fragment, url.username, url.password)
    if url.scheme not in {"https", "http"} or not url.hostname or any(extras):
        return f"{NAME}: the base URL is not a plain http(s) URL"
    return Upstream(
        scheme=url.scheme,
        host=url.hostname,
        port=url.port,
        netloc=url.netloc,
        path=url.path,
    )


def stays_outside(key: str, *, passed: Mapping[str, str]) -> bool:
    return key not in passed and key not in CREDENTIALS and key != BASE_URL


def box_env(auth: Auth, *, base: Upstream, port: int) -> BoxEnv:
    env = auth.env
    passed = FrozenOrderedDict(
        (key, value)
        for key, value in env.items()
        if SETTINGS_THE_BOX_GETS.fullmatch(key)
    )
    kept = FrozenList(
        sorted(key for key in env if stays_outside(key, passed=passed))
    )
    lines = FrozenOrderedDict({
        **passed,
        BASE_URL: f"http://127.0.0.1:{port}{base.path.rstrip('/')}",
        API_KEY: PLACEHOLDER_KEY,
    })
    credential = auth.helper or any(key in env for key in CREDENTIALS)
    refused = (
        None
        if credential
        else f"{NAME}: no credential: no apiKeyHelper, {API_KEY} or {BEARER_SETTING}"
    )
    return BoxEnv(
        lines=FrozenOrderedDict(sorted(lines.items())),
        kept=kept,
        refusal=refused,
    )


def kept_line(kept: Sequence[str]) -> str:
    return f"{NAME}: kept outside the box: {', '.join(kept)}"


def custom_headers(env: Mapping[str, str]) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        (name.strip(), value.strip())
        for line in env.get(CUSTOM_HEADERS, "").splitlines()
        for name, sep, value in (line.partition(":"),)
        if sep and name.strip()
    )


def credential_headers(
    custom: Mapping[str, str],
    *,
    env: Mapping[str, str],
    helper_value: str | None,
) -> FrozenOrderedDict[str, str]:
    out = FrozenOrderedDict(custom)
    if helper_value is not None:
        return out | FrozenOrderedDict({
            "x-api-key": helper_value,
            "authorization": f"Bearer {helper_value}",
        })
    bearer = env.get(BEARER_SETTING)
    key = env.get(API_KEY)
    with_bearer = out | (
        FrozenOrderedDict({"authorization": f"Bearer {bearer}"})
        if bearer is not None
        else FrozenOrderedDict[str, str]()
    )
    return with_bearer | (
        FrozenOrderedDict({"x-api-key": key})
        if key is not None
        else FrozenOrderedDict[str, str]()
    )


def base_prefix(base: Upstream) -> FrozenList[str]:
    return FrozenList(segment for segment in base.path.split("/") if segment)


def allowed_target(target: str, *, prefix: Sequence[str]) -> str | None:
    path, _, query = target.partition("?")
    if (
        any(
            path == "/" + "/".join((*prefix, *endpoint))
            for endpoint in ENDPOINTS
        )
        and query in QUERIES
    ):
        return target
    return None


def betas(values: Sequence[str]) -> tuple[FrozenList[str], FrozenList[str]]:
    seen = FrozenList(
        beta.strip()
        for value in values
        for beta in value.split(",")
        if beta.strip()
    )
    return (
        FrozenList(beta for beta in seen if beta in CLI_BETAS),
        FrozenList(beta for beta in seen if beta not in CLI_BETAS),
    )


def folded(headers: Sequence[tuple[str, str]]) -> bool:
    return any("\r" in value or "\n" in value for _, value in headers)


def has_header(headers: Sequence[tuple[str, str]], *, name: str) -> bool:
    return any(key.lower() == name for key, _ in headers)


def first_header(
    headers: Sequence[tuple[str, str]], *, name: str
) -> str | None:
    return next((value for key, value in headers if key.lower() == name), None)


def explicit_length(
    headers: Sequence[tuple[str, str]], *, limit: int
) -> int | None:
    length = int(first_header(headers, name="content-length") or 0)
    if (
        length < 0
        or length > limit
        or has_header(headers, name="transfer-encoding")
    ):
        return None
    return length


def forwarded(headers: Sequence[tuple[str, str]]) -> Forwarded:
    passed = FrozenOrderedDict(
        (key.lower(), value)
        for key, value in headers
        if CLIENT_HEADERS.fullmatch(key.lower()) and key.lower() != BETA
    )
    kept, unlisted = betas(
        FrozenList(value for key, value in headers if key.lower() == BETA)
    )
    out = passed | (
        FrozenOrderedDict({BETA: ",".join(kept)})
        if kept
        else FrozenOrderedDict[str, str]()
    )
    dropped = FrozenList(
        sorted(
            FrozenOrderedSet(
                key.lower()
                for key, _ in headers
                if not CLIENT_HEADERS.fullmatch(key.lower())
            )
            - REPLACED_HEADERS
        )
    )
    return Forwarded(headers=out, unlisted_betas=unlisted, dropped=dropped)


def with_credential(
    headers: Mapping[str, str], *, credential: Mapping[str, str]
) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict({**headers, **credential})


def relayed_response_headers(
    headers: Sequence[tuple[str, str]],
) -> FrozenList[tuple[str, str]]:
    return FrozenList(
        (key, value) for key, value in headers if key.lower() not in HOP_BY_HOP
    )


def layer_id(tar: bytes) -> str:
    return f"sha256:{sha256(tar).hexdigest()}"
