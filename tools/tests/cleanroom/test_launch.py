from collections.abc import Mapping, Sequence
from pathlib import Path

import msgspec
lazy import pytest

from sm_tools.cleanroom.core.confine import Role
from sm_tools.cleanroom.shell.cleanroom import USAGE, main
from sm_tools.cleanroom.shell.launch import CONFINED, Confined, settings
from sm_tools.shell.checkout import ROOT

WORKTREE = Path("/lanes/world-doors-r2")

type Section = Mapping[str, object]


class Permissions(msgspec.Struct, frozen=True):
    deny: Sequence[str]


class Written(msgspec.Struct, frozen=True):
    permissions: Permissions


def written(role: Role) -> bytes:
    path = Path(ROOT, CONFINED)
    confined = msgspec.toml.decode(path.read_bytes(), type=Confined)
    return settings(confined, role, WORKTREE)


def denied(role: Role) -> Sequence[str]:
    return msgspec.json.decode(written(role), type=Written).permissions.deny


def read_rule(path: str) -> str:
    return f"Read(/{WORKTREE}/{path})"


def test_the_implementer_reads_the_specs_and_not_the_decode_notes() -> None:
    rules = denied(Role.IMPLEMENTER)

    assert read_rule("docs/*.md") in rules
    assert read_rule("docs/behaviours/*.*.md") in rules
    assert read_rule("docs/behaviours") not in rules
    assert read_rule(".agents/skills/blind-reviewer") in rules
    assert read_rule(".agents/skills/implementer") not in rules


def test_the_reviewer_reads_no_spec_or_design() -> None:
    rules = denied(Role.REVIEWER)

    assert read_rule("docs/behaviours") in rules
    assert read_rule("docs/cleanroom") in rules
    assert read_rule(".agents/skills/blind-reviewer") not in rules


def test_both_roles_lose_the_web_and_the_git_history() -> None:
    for role in Role:
        rules = denied(role)
        assert "WebFetch" in rules
        assert "WebSearch" in rules
        assert "Bash(git show *)" in rules
        assert "Bash(git add -A *)" in rules


def test_the_sandbox_holds_the_denies_for_every_command() -> None:
    found = msgspec.json.decode(
        written(Role.IMPLEMENTER), type=Mapping[str, Section]
    )

    match found:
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
    assert sandbox == {
        "enabled": True,
        "failIfUnavailable": True,
        "allowUnsandboxedCommands": False,
        "autoAllowBashIfSandboxed": True,
        "filesystem": {"allowRead": ["~/.cargo", "~/.rustup"]},
    }


def test_the_usage_names_the_launch(
    monkeypatch: pytest.MonkeyPatch, capsys: pytest.CaptureFixture[str]
) -> None:
    monkeypatch.setattr("sys.argv", ["cleanroom", "--help"])

    assert main() == 0
    assert capsys.readouterr().out == f"{USAGE}\n"
    assert "cleanroom launch implementer|reviewer" in USAGE
