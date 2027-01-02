from pathlib import Path, PurePosixPath
from sys import executable
from typing import Final, TypedDict, final

import pytest
from checks.rules.docs import doc_links
from std.codec import Json, JsonValue, Toml, TomlValue
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    OrderedSequence,
)
from std.record import record
lazy from std.collections import OrderedSet

from sm_tools.core.cleanroom.confine import Role
from sm_tools.shell.application.checkout import ROOT
from sm_tools.shell.application.decoding import decoded
from sm_tools.shell.application.process import output, timed
from sm_tools.shell.application.repository.behaviours import spec_paths
from sm_tools.shell.interfaces.cleanroom.cleanroom.cli import USAGE
from sm_tools.shell.interfaces.cleanroom.codex_launch import EXEC, config
from sm_tools.shell.interfaces.cleanroom.codex_projection import (
    Projection,
    project,
    verify_lane,
)
from sm_tools.shell.interfaces.cleanroom.launch import (
    CONFINED,
    Confined,
    settings,
)
from tests.checkout import indexed_checkout

WORKTREE: Final = Path("/lanes/world-doors-r2")

CLI: Final = "sm_tools.shell.interfaces.cleanroom.cleanroom"
GIT: Final = "/usr/bin/git"

LANE: Final = "lane/synthetic"
CRATE: Final = "crates/clean/demo"
VISIBLE: Final = (
    "crates/clean/demo/Cargo.toml",
    "crates/clean/demo/src/lib.rs",
    "crates/clean/demo/tests/vectors.rs",
    "crates/clean/other/src/lib.rs",
    "crates/vector_file/src/lib.rs",
    "scenarios/vectors/demo.toml",
)
SPEC: Final = "docs/behaviours/demo/spec.md"
IMPLEMENTER: Final = ".agents/skills/implementer/SKILL.md"
REVIEWER: Final = ".agents/skills/blind-reviewer/SKILL.md"
HIDDEN: Final = (
    "docs/behaviours/research/decode.md",
    "docs/behaviours/demo/demo.decode.md",
    "docs/behaviours/demo/demo.gaps.md",
    "crates/game/src/lib.rs",
    "tools/cleanroom/secret.txt",
    "crates/oracle/examples/secret.rs",
    "dashboard/secret.txt",
    "movies/secret.bin",
    "rom/secret.bin",
)


type Section = FrozenOrderedDict[str, JsonValue]


class Permissions(TypedDict, extra_items=JsonValue):
    deny: FrozenList[str]


class Written(TypedDict, extra_items=JsonValue):
    permissions: Permissions


def confined_policy() -> Confined:
    path = ROOT / CONFINED
    text = path.read_text(encoding="utf-8")
    return decoded(Toml(Confined).parse(text), str(path))


def written(role: Role) -> bytes:
    return settings(confined_policy(), role, worktree=WORKTREE)


def denied(role: Role) -> OrderedSequence[str]:
    text = written(role).decode()
    match found := decoded(Json(Written).parse(text), "settings"):
        case {"permissions": {"deny": deny}}:
            return deny
        case _:
            raise AssertionError(found)


def read_rule(pattern: str) -> str:
    return f"Read(/{WORKTREE}/{pattern})"


def test_the_implementer_reads_the_specs_and_not_the_decode_notes() -> None:
    rules = denied(Role.IMPLEMENTER)

    assert read_rule("docs/*.md") in rules
    assert read_rule("docs/behaviours/cleanroom/MODEL.md") in rules
    assert read_rule("docs/behaviours/cleanroom/PROCESS.md") in rules
    assert read_rule("docs/behaviours/research") in rules
    assert read_rule("docs/behaviours/*/*.*.md") in rules
    assert read_rule("docs/behaviours/*/*.toml") in rules
    assert read_rule("docs/behaviours") not in rules
    assert read_rule(".agents/skills/blind-reviewer") in rules
    assert read_rule(".agents/skills/implementer") not in rules


def test_the_reviewer_reads_no_spec_or_design() -> None:
    rules = denied(Role.REVIEWER)

    assert read_rule("docs/behaviours") in rules
    assert read_rule("docs/behaviours/cleanroom") in rules
    assert read_rule(".agents/skills/blind-reviewer") not in rules


def visible_files(role: Role, *, folder: Path, files: bytes) -> OrderedSet[str]:
    prefix = read_rule("")[:-1]
    patterns = (
        f"/{rule[len(prefix) : -1]}\n"
        for rule in denied(role)
        if rule.startswith(prefix)
    )
    _ = output("git", "init", "-q", str(folder), check=True)
    _ = (folder / ".gitignore").write_text("".join(patterns), encoding="utf-8")
    ignored = output(
        "git",
        "check-ignore",
        "--no-index",
        "-z",
        "--stdin",
        cwd=folder,
        stdin=files,
        check=True,
    )
    hidden = FrozenOrderedSet.of(ignored.stdout.decode().split("\0"))
    return FrozenOrderedSet.of(
        path
        for path in files.decode().split("\0")
        if path and path not in hidden
    )


def test_confined_readers_can_follow_their_links(tmp_path: Path) -> None:
    specs = FrozenOrderedSet.of(
        path.relative_to(ROOT).as_posix() for path in spec_paths(ROOT).values()
    )
    assert specs
    vectors = FrozenOrderedSet.of(
        path.relative_to(ROOT).as_posix()
        for path in (ROOT / "scenarios/vectors").glob("*.toml")
    )
    assert vectors
    root = indexed_checkout(tmp_path / "source")
    tracked = output("git", "ls-files", "-z", cwd=root, check=True).stdout
    for role in Role:
        files = visible_files(role, folder=tmp_path / role.value, files=tracked)
        assert all(
            not path.startswith("docs/behaviours/research/") for path in files
        )
        assert all(vector in files for vector in vectors)
        if role is Role.IMPLEMENTER:
            assert "docs/behaviours/README.md" in files
            assert all(spec in files for spec in specs)
        else:
            assert all(
                not path.startswith("docs/behaviours/") for path in files
            )
        scope = doc_links.scope_of(
            map(PurePosixPath, files), prefix=PurePosixPath()
        )
        texts = FrozenOrderedDict.of_pairs(
            (path, (ROOT / path).read_text(encoding="utf-8"))
            for path in scope.sources
        )
        assert not doc_links.findings(scope, texts=texts)


def test_both_roles_lose_the_web_and_the_git_history() -> None:
    for role in Role:
        rules = denied(role)
        assert read_rule("docs/behaviours/research") in rules
        assert "WebFetch" in rules
        assert "WebSearch" in rules
        assert "Bash(git show *)" in rules
        assert "Bash(git add -A *)" in rules


def test_the_sandbox_holds_the_denies_for_every_command() -> None:
    text = written(Role.IMPLEMENTER).decode()
    match found := decoded(
        Json(FrozenOrderedDict[str, Section]).parse(text), "settings"
    ):
        case {
            "permissions": {
                "defaultMode": "acceptEdits",
                "blockReadsOutsideWorkingDirectories": True,
            },
            "sandbox": sandbox,
        }:
            pass
        case _:
            raise AssertionError(found)
    match sandbox:
        case {
            "enabled": True,
            "failIfUnavailable": True,
            "allowUnsandboxedCommands": False,
            "autoAllowBashIfSandboxed": True,
            "filesystem": {"allowRead": ["~/.cargo", "~/.rustup"]},
        }:
            return
        case _:
            raise AssertionError(sandbox)


def test_the_usage_names_the_launch() -> None:
    help_page = output(
        executable,
        "-m",
        CLI,
        "--help",
        cwd=ROOT,
    )

    assert help_page.returncode == 0
    assert help_page.stdout.decode() == f"{USAGE}\n"
    assert "cleanroom launch implementer|reviewer" in USAGE


def environment(folder: Path) -> FrozenOrderedDict[str, str]:
    return FrozenOrderedDict(
        ("PATH", str(folder / "bin")),
        ("HOME", str(folder)),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_TEMPLATE_DIR", ""),
        ("SM_SEED_DIR", str(folder / "no-seed")),
        ("SM_LANE_RESERVE_GB", "0"),
        ("SM_LANE_BUILD_GB", "0"),
    )


def git(*args: str, cwd: Path) -> str:
    return (
        output(GIT, *args, cwd=cwd, env=environment(cwd.parent), check=True)
        .stdout.decode()
        .strip()
    )


def repository(folder: Path) -> tuple[Path, str]:
    binaries = folder / "bin"
    binaries.mkdir()
    (binaries / "git").symlink_to(GIT)
    parent = folder / "parent"
    parent.mkdir()
    _ = git("init", "-q", cwd=parent)
    for name in (*VISIBLE, SPEC, IMPLEMENTER, REVIEWER, *HIDDEN):
        path = parent / name
        path.parent.mkdir(parents=True, exist_ok=True)
        _ = path.write_text("synthetic marker\n", encoding="utf-8")
    policy_file = parent / CONFINED
    _ = policy_file.write_bytes((ROOT / CONFINED).read_bytes())
    _ = git("add", ".", cwd=parent)
    _ = git(
        "-c",
        "user.name=Synthetic",
        "-c",
        "user.email=fixture@example.invalid",
        "commit",
        "-qm",
        "fixture",
        cwd=parent,
    )
    return parent, git("rev-parse", "HEAD", cwd=parent)


def checkout(folder: Path) -> tuple[Path, str]:
    parent, base = repository(folder)
    worktree = folder / "lane with spaces"
    _ = git("worktree", "add", "-qb", LANE, str(worktree), base, cwd=parent)
    return worktree, base


@final
@record
class Invocation:
    returncode: int
    stdout: str
    stderr: str


def invoke(*args: str, cwd: Path) -> Invocation:
    result = timed(
        executable,
        "-m",
        CLI,
        "launch",
        *args,
        cwd=cwd,
        env=environment(cwd.parent),
        timeout=45,
    )
    return Invocation(
        returncode=result.returncode, stdout=result.stdout, stderr=result.stderr
    )


@pytest.mark.parametrize("role", FrozenList.of(Role))
def test_codex_projects_the_shared_role_policy(
    role: Role,
    tmp_path: Path,
) -> None:
    worktree, base = checkout(tmp_path)
    confined = confined_policy()
    assert verify_lane(worktree, LANE, base=base) == base
    grants = FrozenList(CRATE) if role is Role.IMPLEMENTER else FrozenList()
    own = (
        confined.implementer if role is Role.IMPLEMENTER else confined.reviewer
    )
    projection = project(
        worktree,
        role,
        deny=FrozenList(*confined.shared, *own.deny),
        allow=confined.visible,
        crates=grants,
    )
    assert not any(Path(item) in projection.read for item in (*HIDDEN, ".git"))
    if role is Role.IMPLEMENTER:
        assert Path(SPEC) in projection.read
        assert Path(IMPLEMENTER) in projection.read
        assert Path(REVIEWER) not in projection.read
        assert FrozenOrderedSet.of(projection.write) == FrozenOrderedSet(
            Path(CRATE) / "Cargo.toml",
            Path(CRATE) / "src",
            Path(CRATE) / "tests",
        )
        assert all(
            Path(item) in projection.read
            or any(Path(item).is_relative_to(path) for path in projection.write)
            for item in VISIBLE
        )
    else:
        assert Path(REVIEWER) in projection.read
        assert Path(SPEC) not in projection.read
        assert Path(IMPLEMENTER) not in projection.read
        assert not projection.write
        assert all(Path(item) in projection.read for item in VISIBLE)


class CodexConfig(TypedDict, extra_items=TomlValue):
    model_provider: str
    model_providers: FrozenOrderedDict[str, FrozenOrderedDict[str, str]]


def test_confined_codex_requests_astra_for_both_roles() -> None:
    assert EXEC.count("--model") == 1
    assert EXEC[-3:] == ("--model", "gpt-6.3-astra", "-")


def test_codex_uses_the_dedicated_key_for_the_selected_endpoint() -> None:
    endpoint = "https://gateway.example.invalid/api/v1"
    projection = Projection(read=FrozenList(), write=FrozenList())
    text = config(projection, endpoint=endpoint)
    match parsed := decoded(Toml(CodexConfig).parse(text), "Codex config"):
        case {"model_provider": name, "model_providers": providers}:
            provider = providers.get(name)
            assert provider is not None
            assert provider.get("base_url") == endpoint
            assert provider.get("env_key") == "OPENAI_API_KEY"
            assert provider.get("wire_api") == "responses"
        case _:
            raise AssertionError(parsed)
    assert "openai_base_url" not in text


def test_codex_refuses_untracked_content_in_a_writable_directory(
    tmp_path: Path,
) -> None:
    folder, _ = checkout(tmp_path)
    (folder / CRATE / "src/linked.rs").symlink_to(folder.parent / "parent")
    confined = confined_policy()
    with pytest.raises(ValueError, match="unauthorized entry"):
        _ = project(
            folder,
            Role.IMPLEMENTER,
            deny=FrozenList(
                *confined.shared,
                *confined.implementer.deny,
            ),
            allow=confined.visible,
            crates=FrozenList(CRATE),
        )


def test_codex_stops_on_tracked_worktree_changes(tmp_path: Path) -> None:
    worktree, base = checkout(tmp_path)
    path = worktree / SPEC
    _ = path.write_text("unreviewed fixture edit", encoding="utf-8")
    with pytest.raises(ValueError, match="without tracked edits"):
        _ = verify_lane(worktree, LANE, base=base)


@pytest.mark.parametrize(
    ("options", "backend_message"),
    FrozenList(
        (("--provider", "codex"), "install Codex CLI"),
        ((), "install the verified"),
    ),
)
def test_launch_stops_before_printing_an_operator_command_when_backend_is_missing(
    options: OrderedSequence[str],
    backend_message: str,
    tmp_path: Path,
) -> None:
    worktree, base = checkout(tmp_path)
    result = invoke(
        *options,
        "reviewer",
        LANE,
        str(worktree),
        base,
        "unused",
        cwd=tmp_path / "parent",
    )
    assert result.returncode == 1, result.stderr
    assert backend_message in result.stdout
    assert "Operator launch command" not in result.stdout


def test_codex_requires_the_native_tool_host(tmp_path: Path) -> None:
    worktree, base = checkout(tmp_path)
    native = tmp_path / "bin/codex"
    native.touch(mode=0o700)
    resources = tmp_path / "codex-resources"
    resources.mkdir()
    (resources / "bwrap").touch()
    result = invoke(
        "--provider",
        "codex",
        "reviewer",
        LANE,
        str(worktree),
        base,
        "unused",
        cwd=tmp_path / "parent",
    )
    assert result.returncode == 1
    assert "codex-code-mode-host" in result.stdout
    assert "Operator launch command" not in result.stdout


def test_explicit_claude_retains_the_positional_command(tmp_path: Path) -> None:
    parent, base = repository(tmp_path)
    worktree = tmp_path / "a lane"
    fields = ("implementer", LANE, str(worktree), base, "a brief")
    legacy = invoke(*fields, cwd=parent)
    assert legacy.returncode == 0, legacy.stderr
    assert "claude -p --settings" in legacy.stdout
    _ = git("worktree", "remove", str(worktree), cwd=parent)
    _ = git("branch", "-D", LANE, cwd=parent)
    result = invoke("--provider", "claude", *fields, cwd=parent)
    assert result.returncode == 0, result.stderr
    assert result.stdout == legacy.stdout


def require_namespaces(tmp_path: Path) -> None:
    bubblewrap = Path("/usr/bin/bwrap")
    if not bubblewrap.is_file():
        pytest.skip("bubblewrap is unavailable")
    namespace = timed(
        str(bubblewrap),
        "--unshare-user",
        "--unshare-pid",
        "--unshare-ipc",
        "--unshare-uts",
        "--unshare-net",
        "--ro-bind",
        "/",
        "/",
        "--",
        "/usr/bin/true",
        env=environment(tmp_path),
        timeout=10,
    )
    if namespace.returncode:
        pytest.skip(f"bubblewrap namespaces unavailable: {namespace.stderr}")


def test_positional_claude_reviewer_emits_the_guarded_launcher(
    tmp_path: Path,
) -> None:
    require_namespaces(tmp_path)
    worktree, base = checkout(tmp_path)
    claude = tmp_path / "bin/claude"
    _ = claude.write_text(
        """#!/usr/bin/dash
if [ "$*" = "--restricted auth status" ]; then
    if [ -n "$ANTHROPIC_AUTH_TOKEN" ]; then
        echo '{"authMethod": "oauth_token"}'
    elif [ -n "$ANTHROPIC_API_KEY" ]; then
        echo '{"authMethod": "api_key"}'
    else
        echo '{"authMethod": "none"}'
        exit 1
    fi
    exit 0
fi
case " $* " in
    *" --bare "*) exit 96 ;;
    *" --tools Read,Grep,Glob "*" --version ") echo '2.1.357 (Claude Code)' ;;
    *) exit 97 ;;
esac
""",
        encoding="utf-8",
    )
    claude.chmod(0o755)
    (tmp_path / ".cargo/registry").mkdir(parents=True)
    (
        tmp_path
        / ".rustup/toolchains/nightly-2026-11-25-x86_64-unknown-linux-gnu"
    ).mkdir(parents=True)
    result = invoke(
        "reviewer",
        LANE,
        str(worktree),
        base,
        str(tmp_path / "reviewed clean diff"),
        cwd=tmp_path / "parent",
    )
    assert result.returncode == 0, result.stdout + result.stderr
    assert "Claude blind review uses read-only tools" in result.stdout
    assert "launch --provider claude reviewer" in result.stdout
    assert result.stdout.rstrip().endswith("--run")

    _ = claude.write_text(
        claude.read_text(encoding="utf-8").replace("api_key", "none"),
        encoding="utf-8",
    )
    refused = invoke(
        "reviewer", LANE, str(worktree), base, "unused", cwd=tmp_path / "parent"
    )
    assert refused.returncode == 1
    assert "did not recognize ANTHROPIC_API_KEY" in refused.stdout
    assert "Operator launch command" not in refused.stdout
