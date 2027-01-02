import os
from pathlib import Path
from shlex import split
from subprocess import PIPE
from typing import Final, final

from std.collections import FrozenList, FrozenOrderedDict, OrderedSequence
from std.record import record
from std.result import Err

from sm_tools.core.cleanroom.provider_route import OPENAI, credentials
from sm_tools.shell.application.io import (
    ensure_directory,
    file_task,
    is_file,
    read_text,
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
from sm_tools.shell.interfaces.cleanroom.codex_probe import PROBE
from sm_tools.shell.interfaces.cleanroom.codex_projection import (
    WORKSPACE,
    Projection,
)

MODEL: Final = "gpt-6.3-astra"
VERSION: Final = "codex-cli 0.180.0"
PROFILE: Final = "sm-cleanroom"
PROBE_ENDPOINT: Final = "https://gateway.example.invalid/v1"
BWRAP: Final = "/usr/bin/bwrap"
CODEX: Final = "/provider/bin/codex"
TOOL_HOST: Final = "codex-code-mode-host"
CLAUDE: Final = "/provider/bin/claude"
CLAUDE_SETTINGS: Final = "/state/settings.json"
CODEX_HOME: Final = "/state"
PRIVATE_TEMP: Final = str(Path("/") / "tmp")
NAMESPACE_END: Final = FrozenList("--chdir", str(WORKSPACE), "--")
TOOL_ENV: Final = FrozenOrderedDict[str, str](
    ("CARGO_HOME", "/cargo"),
    ("CARGO_NET_OFFLINE", "true"),
    ("CARGO_TARGET_DIR", f"{PRIVATE_TEMP}/target"),
    ("CARGO_BUILD_JOBS", "2"),
    ("CARGO_INCREMENTAL", "0"),
    ("HOME", "/home"),
    ("PATH", "/rust/bin:/provider/codex-path:/usr/bin:/bin"),
    ("SHELL", "/bin/bash"),
    ("TMPDIR", PRIVATE_TEMP),
)
SYSTEM: Final = FrozenList(
    "/usr",
    "/bin",
    "/lib",
    "/lib64",
    "/provider",
    "/rust",
)
EXEC: Final = FrozenList(
    CODEX,
    "exec",
    "--strict-config",
    "--ephemeral",
    "--skip-git-repo-check",
    "--no-read-memories",
    "--no-subagents",
    "--web-search",
    "disabled",
    "--model",
    MODEL,
    "-",
)


def native_codex() -> Path:
    installed = installed_program("codex")
    if installed is None:
        message = "install Codex CLI 0.180.0 with its native sandbox"
        raise ValueError(message)
    entry = resolved(Path(installed), strict=True)
    if entry.name == "codex.js":
        candidate = (
            entry.parent.parent
            / "node_modules/@openai/codex-linux-x64"
            / "vendor/x86_64-unknown-linux-musl/bin/codex"
        )
    else:
        candidate = entry
    native = resolved(candidate, strict=True)
    if not is_file(native.parent.parent / "codex-resources/bwrap"):
        message = "Codex native sandbox resources are missing"
        raise ValueError(message)
    host = native.with_name(TOOL_HOST)
    if installed_program(str(host)) is None:
        message = f"install the executable {TOOL_HOST} next to {VERSION}"
        raise ValueError(message)
    return native


def config(projection: Projection, *, endpoint: str) -> str:
    roots = (
        path.parent if path.name == "Cargo.toml" else path
        for path in projection.write
    )
    paths = FrozenOrderedDict[str, str](
        *((path, "read") for path in SYSTEM),
        ("/workspace", "read"),
        (PRIVATE_TEMP, "write"),
        ("/cargo", "write"),
        ("/state", "none"),
        *((str(WORKSPACE / root), "write") for root in roots),
    )
    permitted = "".join(
        f'"{path}" = "{mode}"\n' for path, mode in paths.items()
    )
    environment = "".join(
        f'{key} = "{value}"\n' for key, value in TOOL_ENV.items()
    )
    return (
        f'model_provider = "{PROFILE}"\n'
        f'default_permissions = "{PROFILE}"\napproval_policy = "never"\n'
        'forced_login_method = "api"\nweb_search = "disabled"\n'
        f"[model_providers.{PROFILE}]\n"
        'name = "Clean room"\nwire_api = "responses"\n'
        f'base_url = "{endpoint}"\nenv_key = "OPENAI_API_KEY"\n'
        "[features]\napps = false\nplugins = false\nhooks = false\n"
        "memories = false\ncode_mode = false\n"
        "multi_agent_v2 = false\nshell_snapshot = false\napi_key_model_discovery = false\n"
        "request_permissions = false\nrequest_permissions_tool = false\n"
        "[agents]\nenabled = false\n"
        f"[permissions.{PROFILE}.filesystem]\n"
        '":minimal" = "read"\n'
        f"{permitted}"
        f"[permissions.{PROFILE}.network]\nenabled = false\n"
        '[shell_environment_policy]\ninherit = "none"\n'
        f"[shell_environment_policy.set]\n{environment}"
    )


@final
@record
class Backend:
    native: Path
    rust: Path
    registry: Path


def namespace(
    worktree: Path,
    projection: Projection,
    *,
    settings: Path,
    backend: Backend,
    rules: Path | None,
) -> FrozenList[str]:
    mounts = (
        (option, str(worktree / path), str(WORKSPACE / path))
        for option, paths in (
            ("--ro-bind", projection.read),
            ("--bind", projection.write),
        )
        for path in paths
    )
    return FrozenList(
        BWRAP,
        "--unshare-user",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--die-with-parent",
        "--new-session",
        "--ro-bind",
        "/usr/bin",
        "/usr/bin",
        "--ro-bind",
        "/usr/lib",
        "/usr/lib",
        "--ro-bind",
        "/usr/libexec",
        "/usr/libexec",
        "--ro-bind-try",
        "/usr/lib64",
        "/usr/lib64",
        "--symlink",
        "usr/bin",
        "/bin",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--ro-bind",
        "/dev/null",
        "/usr/bin/git",
        "--symlink",
        "/usr/bin/gcc",
        "/etc/alternatives/cc",
        "--tmpfs",
        "/usr/lib/git-core",
        "--dev",
        "/dev",
        "--proc",
        "/proc",
        "--dir",
        "/home",
        "--size",
        "1610612736",
        "--tmpfs",
        PRIVATE_TEMP,
        "--tmpfs",
        CODEX_HOME,
        "--ro-bind",
        "/etc/ssl/certs",
        "/etc/ssl/certs",
        "--ro-bind",
        "/etc/resolv.conf",
        "/etc/resolv.conf",
        *provider_mounts(backend.native, settings=settings, rules=rules),
        "--ro-bind",
        str(backend.rust),
        "/rust",
        "--tmpfs",
        "/cargo",
        "--ro-bind",
        str(backend.registry),
        "/cargo/registry",
        *(part for mount in mounts for part in mount),
    )


def provider_mounts(
    native: Path,
    *,
    settings: Path,
    rules: Path | None,
) -> FrozenList[str]:
    if rules is None:
        return FrozenList(
            "--ro-bind",
            str(native),
            CLAUDE,
            "--ro-bind",
            str(settings),
            CLAUDE_SETTINGS,
        )
    resources = native.parent.parent
    return FrozenList(
        "--ro-bind",
        str(native),
        CODEX,
        "--ro-bind",
        str(native.with_name(TOOL_HOST)),
        f"/provider/bin/{TOOL_HOST}",
        "--ro-bind",
        str(resources / "codex-resources/bwrap"),
        "/provider/codex-resources/bwrap",
        "--ro-bind",
        str(resources / "codex-path/rg"),
        "/provider/codex-path/rg",
        "--ro-bind",
        str(settings),
        f"{CODEX_HOME}/config.toml",
        "--ro-bind",
        str(rules),
        f"{CODEX_HOME}/rules/cleanroom.rules",
    )


def isolated_env() -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(*TOOL_ENV.items(), ("CODEX_HOME", CODEX_HOME))


def command_rules(commands: OrderedSequence[str]) -> str:
    return "".join(
        f'prefix_rule(pattern={split(command)!r}, decision="forbidden")\n'
        for command in commands
    )


def selected_credentials(provider: str) -> FrozenOrderedDict[str, str]:
    names = (
        f"SM_CLEANROOM_{provider}_API_KEY",
        f"SM_CLEANROOM_{provider}_BASE_URL",
    )
    supplied: FrozenOrderedDict[str, str | None] = FrozenOrderedDict.of_pairs(
        (name, os.environ.get(name)) for name in names
    )
    match result := credentials(provider, supplied=supplied):
        case Err(message):
            raise ValueError(message)
        case _:
            return result.value


def run_codex(
    worktree: Path,
    projection: Projection,
    *,
    commands: OrderedSequence[str],
    brief: Path | None,
) -> int:
    home = user_home()
    backend = Backend(
        native=native_codex(),
        rust=home
        / ".rustup/toolchains/nightly-2026-11-25-x86_64-unknown-linux-gnu",
        registry=home / ".cargo/registry",
    )
    with temporary_directory(prefix="sm-cleanroom-codex-") as scratch:
        settings = scratch / "config.toml"
        rules = scratch / "cleanroom.rules"
        selected = (
            selected_credentials(OPENAI)
            if brief is not None
            else FrozenOrderedDict[str, str]()
        )
        endpoint = selected.get("OPENAI_BASE_URL", PROBE_ENDPOINT)
        write_text(settings, config(projection, endpoint=endpoint))
        write_text(rules, command_rules(commands))
        envelope = namespace(
            worktree,
            projection,
            settings=settings,
            backend=backend,
            rules=rules,
        )
        verify_workspace(envelope)
        verify_backend(backend, rules, writable=bool(projection.write))
        if brief is None:
            return 0
        run_env = isolated_env() | selected
        with file_task(brief.open, "rb") as payload:
            return foreground(
                FrozenList(*envelope, *NAMESPACE_END, *EXEC),
                stdin=payload,
                stderr=PIPE,
                env=run_env,
            ).returncode


def verify_workspace(envelope: OrderedSequence[str]) -> None:
    env = isolated_env()
    version = timed(
        *envelope, *NAMESPACE_END, CODEX, "--version", timeout=15, env=env
    )
    if version.returncode or version.stdout.strip() != VERSION:
        message = f"requires the verified {VERSION} and working bubblewrap"
        raise ValueError(message)
    cargo = timed(
        *envelope,
        *NAMESPACE_END,
        "/rust/bin/cargo",
        "metadata",
        "--no-deps",
        "--format-version=1",
        "--locked",
        "--offline",
        timeout=15,
        env=env,
    )
    if cargo.returncode:
        message = (
            f"Cargo cannot read the projected workspace: {cargo.stderr.strip()}"
        )
        raise ValueError(message)


def verify_backend(backend: Backend, rules: Path, *, writable: bool) -> None:
    with temporary_directory(prefix="sm-cleanroom-probe-") as scratch:
        fixture = scratch
        projection = fixture_projection(fixture, writable=writable)
        settings = fixture / "config.toml"
        write_text(
            settings,
            config(projection, endpoint=PROBE_ENDPOINT),
        )
        auth = fixture / "auth.json"
        write_text(auth, "synthetic auth file")
        envelope = namespace(
            fixture, projection, settings=settings, backend=backend, rules=rules
        )
        env = FrozenOrderedDict(
            *isolated_env().items(),
            ("OPENAI_API_KEY", "synthetic-frontend-credential"),
            ("OPENAI_BASE_URL", PROBE_ENDPOINT),
        )
        probe = fixture / "probe.py"
        write_text(probe, PROBE)
        result = timed(
            *envelope,
            "--unshare-net",
            "--ro-bind",
            str(probe),
            "/probe.py",
            "--ro-bind",
            str(auth),
            "/state/auth.json",
            *NAMESPACE_END,
            "/usr/bin/python3",
            "/probe.py",
            "write" if writable else "read",
            timeout=15,
            env=env,
        )
        if result.returncode:
            message = (
                f"synthetic Codex command check failed: {result.stderr.strip()}"
            )
            raise ValueError(message)
        if writable and (
            read_text(fixture / "writable/created") != "synthetic writable"
            or "# synthetic patch" not in read_text(fixture / "Cargo.toml")
        ):
            message = "synthetic writes did not reach the lane"
            raise ValueError(message)


def fixture_projection(fixture: Path, *, writable: bool) -> Projection:
    visible = fixture / "visible"
    write_text(visible, "synthetic visible")
    write_text(fixture / "hidden", "synthetic hidden")
    write_text(fixture / ".git", "synthetic history")
    ensure_directory(fixture / "writable")
    ensure_directory(fixture / "src")
    manifest = fixture / "Cargo.toml"
    write_text(
        manifest,
        '[package]\nname = "synthetic"\nversion = "0.0.0"\nedition = "2024"\n',
    )
    write_text(
        fixture / "src/lib.rs",
        "#[test] fn synthetic() { assert_eq!(2 + 2, 4); }\n",
    )
    write_text(
        fixture / "Cargo.lock",
        'version = 4\n\n[[package]]\nname = "synthetic"\nversion = "0.0.0"\n',
    )
    sources = (Path("visible"), Path("src/lib.rs"), Path("Cargo.lock"))
    return Projection(
        read=FrozenList.of(
            sources if writable else (*sources, Path("Cargo.toml"))
        ),
        write=FrozenList.of(
            (Path("writable"), Path("Cargo.toml")) if writable else ()
        ),
    )
