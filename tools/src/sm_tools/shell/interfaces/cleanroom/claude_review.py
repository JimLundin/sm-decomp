from pathlib import Path
from subprocess import PIPE
from typing import Final

from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.cleanroom.provider_route import ANTHROPIC
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    resolved,
    temporary_directory,
    user_home,
)
from sm_tools.shell.application.process import (
    foreground,
    installed_program,
    timed,
)
from sm_tools.shell.interfaces.cleanroom.codex_launch import (
    CLAUDE,
    CLAUDE_SETTINGS,
    NAMESPACE_END,
    TOOL_ENV,
    Backend,
    fixture_projection,
    namespace,
    selected_credentials,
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
    "--bare",
    "--strict-mcp-config",
    "--no-session-persistence",
    "--tools",
    "Read,Grep,Glob",
))
VERIFY: Final = r"""
from pathlib import Path

parent = Path("/workspace")
visible = parent / "visible"
assert visible.read_text() == "synthetic visible"
assert not (parent / "hidden").exists()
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
    version = timed(*arguments, *COMMAND, "--version", timeout=15, env=env)
    if version.returncode or version.stdout.strip() != VERSION:
        message = f"requires the verified {VERSION} and working bubblewrap"
        raise ValueError(message)
    check = timed(
        *arguments, "/usr/bin/python3", "-c", VERIFY, timeout=15, env=env
    )
    if check.returncode:
        message = f"synthetic Claude reviewer source confinement failed: {check.stderr.strip()}"
        raise ValueError(message)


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
        arguments = (*isolated, "--remount-ro", "/", *NAMESPACE_END)
        if brief is None:
            return 0
        selected = selected_credentials(ANTHROPIC)
        env = reviewer_env() | selected
        with file_task(brief.open, "rb") as payload:
            return foreground(
                FrozenList((*arguments, *COMMAND)),
                stdin=payload,
                stderr=PIPE,
                env=env,
            ).returncode
