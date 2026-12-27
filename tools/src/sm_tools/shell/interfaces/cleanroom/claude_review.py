from os import getenv
from pathlib import Path
from subprocess import PIPE
from typing import Final

from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    OrderedMapping,
    OrderedSequence,
)
from std.result import Err

from sm_tools.core.cleanroom.provider_route import (
    BEARER_ENV,
    CLAUDE_BEARER_ENV,
    CLAUDE_KEY,
    CLAUDE_ROUTE,
    claude_credentials,
)
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    resolved,
    temporary_directory,
    user_home,
    write_text,
)
from sm_tools.shell.application.process import (
    foreground,
    installed_program,
    timed,
)
from sm_tools.shell.interfaces.cleanroom.claude_landlock import LANDLOCK
from sm_tools.shell.interfaces.cleanroom.codex_launch import (
    CLAUDE,
    CLAUDE_SETTINGS,
    NAMESPACE_END,
    TOOL_ENV,
    Backend,
    fixture_projection,
    namespace,
)
from sm_tools.shell.interfaces.cleanroom.codex_projection import (
    Projection,
)

VERSION: Final = "2.1.357 (Claude Code)"
COMMAND: Final = FrozenList((
    CLAUDE,
    "-p",
    "--settings",
    CLAUDE_SETTINGS,
    "--restricted",
    "--strict-mcp-config",
    "--no-session-persistence",
    "--tools",
    "Read,Grep,Glob",
))
TOKEN_ENV: Final = FrozenOrderedDict[str, str]((
    ("CLAUDE_CODE_DISABLE_CLAUDE_MDS", "1"),
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
    ("CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC", "1"),
    ("CLAUDE_CODE_DISABLE_OFFICIAL_MARKETPLACE_AUTOINSTALL", "1"),
    ("SHELL", "/usr/bin/false"),
    ("ENABLE_TOOL_SEARCH", "false"),
))
KEY_COMMAND: Final = FrozenList((*COMMAND, "--bare"))
TOKEN_COMMAND: Final = FrozenList((
    *COMMAND,
    "--disable-slash-commands",
    "--mcp-config",
    '{"mcpServers":{}}',
))
TOKEN_GUARD: Final = ("/usr/bin/python3", "-I", "-c", LANDLOCK)
VERIFY: Final = r"""
from pathlib import Path

parent = Path("/workspace")
visible = parent / "visible"
assert visible.read_text() == "synthetic visible"
assert not (parent / "hidden").exists()
for startup in (
    "/workspace/CLAUDE.md", "/workspace/.claude/settings.json",
    "/home/.claude", "/state/.credentials.json",
    "/etc/claude-code", "/run/user",
):
    assert not Path(startup).exists(), startup
for operation in (
    lambda: visible.write_text("changed"), lambda: visible.chmod(0o700),
    visible.unlink, lambda: visible.rename(parent / "renamed"),
    lambda: (parent / "created").touch(),
):
    try:
        operation()
    except OSError:
        pass
    else:
        raise AssertionError("reviewer write succeeded")
Path("/tmp/reviewer-artifact").write_text("synthetic artifact")
"""


def reviewer_env() -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict((
        *TOOL_ENV.items(),
        ("CLAUDE_CONFIG_DIR", "/state"),
    ))


def backend() -> Backend:
    installed = installed_program("claude")
    if installed is None:
        message = f"install the verified {VERSION} native binary"
        raise ValueError(message)
    home = user_home()
    return Backend(
        native=resolved(Path(installed), strict=True),
        rust=home
        / ".rustup/toolchains/nightly-2026-11-25-x86_64-unknown-linux-gnu",
        registry=home / ".cargo/registry",
    )


def verify_claude(runtime: Backend, settings: Path, *, scratch: Path) -> None:
    fixture = scratch / "fixture"
    ensure_directory(fixture)
    projection = fixture_projection(fixture, writable=False)
    isolated = namespace(
        fixture, projection, settings=settings, backend=runtime, rules=None
    )
    arguments = (
        *isolated,
        "--unshare-net",
        "--remount-ro",
        "/",
        *NAMESPACE_END,
    )
    env = reviewer_env()
    version = timed(*arguments, *KEY_COMMAND, "--version", timeout=15, env=env)
    if version.returncode or version.stdout.strip() != VERSION:
        message = f"requires the verified {VERSION} and working bubblewrap"
        raise ValueError(message)
    check = timed(
        *arguments, "/usr/bin/python3", "-c", VERIFY, timeout=15, env=env
    )
    if check.returncode:
        message = f"synthetic Claude reviewer source confinement failed: {check.stderr.strip()}"
        raise ValueError(message)


def selected_claude_credentials() -> FrozenOrderedDict[str, str]:
    supplied = FrozenOrderedDict[str, str | None](
        (name, getenv(name))
        for name in (CLAUDE_KEY, CLAUDE_ROUTE, CLAUDE_BEARER_ENV)
    )
    match result := claude_credentials(supplied):
        case Err(message):
            raise ValueError(message)
        case _:
            return result.value


def verify_token(arguments: OrderedSequence[str]) -> None:
    enclosure = (
        *arguments,
        "--unshare-net",
        "--remount-ro",
        "/",
        *NAMESPACE_END,
    )
    env = reviewer_env() | TOKEN_ENV
    probe = (
        VERIFY
        + r"""
import os
from errno import EACCES, ENOENT

fd = os.open("/workspace", os.O_PATH | os.O_CLOEXEC)
assert os.readlink(f"/proc/self/fd/{fd}") == "/workspace"
os.close(fd)
pid = os.getpid()
for path in (
    "/proc/self/environ", "/proc/thread-self/environ", "/proc/self/mem",
    f"/proc/{pid}/environ", f"/proc/{pid}/task/{pid}/environ",
    "/proc/self/root/proc/self/environ", "/dev/fd/3",
):
    try:
        fd = os.open(path, os.O_RDONLY)
    except OSError as failure:
        assert failure.errno in {EACCES, ENOENT}
    else:
        os.close(fd)
        raise AssertionError("process data or inherited descriptor was readable")
"""
    )
    access = timed(
        *enclosure,
        *TOKEN_GUARD,
        "/usr/bin/python3",
        "-c",
        probe,
        timeout=15,
        env=env,
    )
    if access.returncode:
        message = "bearer-token reviewer requires Linux x86-64 and working Landlock source and process isolation"
        raise ValueError(message)
    version = timed(
        *enclosure,
        *TOKEN_GUARD,
        *TOKEN_COMMAND,
        "--version",
        timeout=15,
        env=env,
    )
    if version.returncode or version.stdout.strip() != VERSION:
        message = "bearer-token reviewer flags are unavailable"
        raise ValueError(message)
    verify_token_status(FrozenList(enclosure), env=env)


def verify_token_status(
    enclosure: OrderedSequence[str],
    *,
    env: OrderedMapping[str, str],
) -> None:
    auth_status = (
        *enclosure,
        *TOKEN_GUARD,
        CLAUDE,
        "--restricted",
        "auth",
        "status",
    )
    empty = timed(*auth_status, env=env, timeout=15)
    if empty.returncode != 1 or '"authMethod": "none"' not in empty.stdout:
        message = (
            "Claude recognized unexpected credentials in the confined reviewer"
        )
        raise ValueError(message)
    synthetic = FrozenOrderedDict[str, str]((
        (BEARER_ENV, "synthetic-token"),
        ("ANTHROPIC_BASE_URL", "https://gateway.example.invalid"),
    ))
    status = timed(
        *auth_status,
        timeout=15,
        env=FrozenOrderedDict((*env.items(), *synthetic.items())),
    )
    if status.returncode or '"authMethod": "oauth_token"' not in status.stdout:
        message = "installed Claude did not recognize a bearer token inside the confined reviewer"
        raise ValueError(message)


def verify_token_fixture(
    runtime: Backend,
    settings: Path,
    *,
    scratch: Path,
) -> None:
    fixture = scratch / "fixture"
    ensure_directory(fixture)
    projection = fixture_projection(fixture, writable=False)
    ensure_directory(fixture / ".claude")
    write_text(fixture / "CLAUDE.md", "synthetic startup sentinel")
    write_text(fixture / ".claude/settings.json", "{}")
    isolated = namespace(
        fixture, projection, settings=settings, backend=runtime, rules=None
    )
    verify_token(isolated)


def run_reviewer(
    worktree: Path,
    projection: Projection,
    *,
    encoded: bytes,
    brief: Path | None,
) -> int:
    runtime = backend()
    with temporary_directory(prefix="sm-cleanroom-claude-") as scratch:
        settings = scratch / "settings.json"
        _ = file_task(settings.write_bytes, encoded)
        verify_claude(runtime, settings, scratch=scratch)
        isolated = namespace(
            worktree, projection, settings=settings, backend=runtime, rules=None
        )
        if brief is None:
            return 0
        selected = selected_claude_credentials()
        if BEARER_ENV in selected:
            verify_token_fixture(runtime, settings, scratch=scratch)
            arguments = (
                *isolated,
                "--remount-ro",
                "/",
                *NAMESPACE_END,
            )
            command = FrozenList((*TOKEN_GUARD, *TOKEN_COMMAND))
            env = reviewer_env() | TOKEN_ENV | selected
        else:
            arguments = (*isolated, "--remount-ro", "/", *NAMESPACE_END)
            command = KEY_COMMAND
            env = reviewer_env() | selected
        with file_task(brief.open, "rb") as payload:
            return foreground(
                FrozenList((*arguments, *command)),
                stdin=payload,
                stderr=PIPE,
                env=env,
            ).returncode
