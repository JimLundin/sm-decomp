from pathlib import Path
from sys import executable
from typing import Final, TypedDict

from checks.rules.docs import doc_links
from std.collections import (
    FrozenList,
    FrozenOrderedDict,
    FrozenOrderedSet,
    ReadableSequence,
)
from std.decode import decoded_json, decoded_toml
from std.schema import JsonValue
lazy from std.collections import OrderedSet

from sm_tools.cleanroom.core.confine import Role
from sm_tools.cleanroom.shell.cleanroom.cli import USAGE
from sm_tools.cleanroom.shell.launch import CONFINED, Confined, settings
from sm_tools.repository.shell.behaviours import spec_paths
from sm_tools.shell.checkout import ROOT
from sm_tools.shell.decoding import decoded
from sm_tools.shell.process import output

WORKTREE: Final = Path("/lanes/world-doors-r2")

type Section = FrozenOrderedDict[str, JsonValue]


class Permissions(TypedDict, extra_items=JsonValue):
    deny: FrozenList[str]


class Written(TypedDict, extra_items=JsonValue):
    permissions: Permissions


def written(role: Role) -> bytes:
    path = Path(ROOT, CONFINED)
    text = path.read_text(encoding="utf-8")
    confined = decoded(decoded_toml(text, Confined), str(path))
    return settings(confined, role, worktree=WORKTREE)


def denied(role: Role) -> ReadableSequence[str]:
    match found := decoded(
        decoded_json(written(role).decode(), Written), "settings"
    ):
        case {"permissions": {"deny": deny}}:
            return deny
        case _:
            raise AssertionError(found)


def read_rule(path: str) -> str:
    return f"Read(/{WORKTREE}/{path})"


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


def visible_files(role: Role, *, folder: Path) -> OrderedSet[str]:
    prefix = read_rule("")[:-1]
    patterns = (
        f"/{rule[len(prefix) : -1]}\n"
        for rule in denied(role)
        if rule.startswith(prefix)
    )
    _ = output("git", "init", "-q", folder, check=True)
    _ = (folder / ".gitignore").write_text("".join(patterns), encoding="utf-8")
    files = output("git", "ls-files", "-z", cwd=ROOT, check=True).stdout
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
    hidden = FrozenOrderedSet(ignored.stdout.decode().split("\0"))
    return FrozenOrderedSet(
        path
        for path in files.decode().split("\0")
        if path and path not in hidden
    )


def test_confined_readers_can_follow_their_links(tmp_path: Path) -> None:
    specs = FrozenOrderedSet(
        path.relative_to(ROOT).as_posix() for path in spec_paths(ROOT).values()
    )
    assert specs
    vectors = FrozenOrderedSet(
        path.relative_to(ROOT).as_posix()
        for path in (ROOT / "scenarios/vectors").glob("*.toml")
    )
    assert vectors
    for role in Role:
        files = visible_files(role, folder=tmp_path / role.value)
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
        scope = doc_links.scope_of(files, prefix=".")
        texts = FrozenOrderedDict(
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
        decoded_json(text, FrozenOrderedDict[str, Section]), "settings"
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
        "sm_tools.cleanroom.shell.cleanroom",
        "--help",
        cwd=ROOT,
    )

    assert help_page.returncode == 0
    assert help_page.stdout.decode() == f"{USAGE}\n"
    assert "cleanroom launch implementer|reviewer" in USAGE
