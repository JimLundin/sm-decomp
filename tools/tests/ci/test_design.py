from typing import Final
lazy from collections.abc import Mapping, Sequence
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core import design
from sm_tools.ci.core.design import (
    ARITHMETIC,
    EXCEPTIONS,
    MEMBERS,
    MODULES,
    NAMES,
    PLAYED,
    RATIO,
    REPLAY,
    REPLAY_LINES,
    TEST_LINES,
    Change,
    Tree,
)
from sm_tools.ci.shell import design as design_command
from sm_tools.shell.git import git

CAMERA: Final = "crates/clean/camera/src/lib.rs"
MODEL: Final = "crates/clean/projectiles/src/lib.rs"
SCENES: Final = "crates/clean/scenes/src/"
WORDS: Final = FrozenList(("ridley", "shaft"))
LEDGER: Final = (
    '[thresholds]\nmembers = 6\n\n[names]\nwords = ["ridley", "shaft"]\n'
)

WRAPPING: Final = """
use std::num::Wrapping;
fn available(count: u16, cooldown: u16) -> bool {
    // wrapping_sub in a comment
    let text = "cast_signed in a string";
    count.wrapping_sub(5).cast_signed() < 0 && u16::wrapping_add(cooldown, 1) == 1
}
fn wrapping_label(cast_signed: u16) -> u16 { cast_signed }
fn plain(count: Wrapping<u16>) -> bool { count.0.saturating_sub(1).cast() == 0 }
#[cfg(test)]
mod tests {
    fn a() { let _ = Wrapping(1u8.wrapping_add(1).cast_unsigned()); }
}
"""

CENTRAL: Final = """
pub struct State { pub samus: Samus, pub camera: Camera }
pub struct Content { pub ridley: Option<Ridley> }
pub struct Marker;
pub enum Fault { Pose(Pose), Hud, Ridley { ribs: u8 } }
pub struct Outputs {}
fn step() { struct Local { a: u8 } }
"""

EXCEPTION: Final = (
    '[[exception]]\npath = "a.rs"\nrule = "comment"\nreason = "r"\n'
)

BASE: Final[FrozenOrderedDict[str, str]] = FrozenOrderedDict((
    (CAMERA, "fn a(x: u16, y: u16) -> bool {\n    x < y\n}\n"),
    (PLAYED, CENTRAL),
    (f"{SCENES}title/state.rs", "fn a() {}\n"),
    (f"{REPLAY}played/intro.rs", "fn a() {}\n"),
))
NO_EXCEPTIONS: Final[FrozenOrderedDict[str, FrozenList[str]]] = (
    FrozenOrderedDict()
)


def measured(
    files: Mapping[str, str],
    excepted: Mapping[str, Sequence[str]] = NO_EXCEPTIONS,
) -> design.Measured:
    return design.measured(Tree(files=files, excepted=excepted), WORDS)


def counts(held: design.Measured, measure: str) -> FrozenOrderedDict[str, int]:
    subjects = held.get(measure, design.NO_SUBJECTS)
    return FrozenOrderedDict(
        (subject, found.count) for subject, found in subjects.items()
    )


def found(planted: Mapping[str, str]) -> FrozenList[Change]:
    head = FrozenOrderedDict((*BASE.items(), *planted.items()))
    return design.changes(measured(BASE), measured(head))


def test_arithmetic_counts_calls_and_wrapping_outside_tests_text_and_types() -> (
    None
):
    files = {
        MODEL: WRAPPING,
        "crates/clean/types/src/lib.rs": WRAPPING,
        "crates/clean/camera/tests/spec.rs": WRAPPING,
        "crates/game/src/production/oam.rs": WRAPPING,
    }
    assert counts(measured(files), ARITHMETIC) == {
        "crates/clean/projectiles Wrapping": 2,
        "crates/clean/projectiles calls": 3,
        "crates/clean/types calls": 3,
    }


def test_members_are_the_fields_and_variants_of_the_central_types() -> None:
    assert counts(measured({PLAYED: CENTRAL}), MEMBERS) == {
        f"{PLAYED} Content": 1,
        f"{PLAYED} State": 2,
        f"{PLAYED} Outputs": 0,
        f"{PLAYED} Fault": 3,
    }
    assert sum(counts(measured({}), MEMBERS).values()) == 0


def test_the_other_measures_count_modules_names_exceptions_and_proof_lines() -> (
    None
):
    files = {
        PLAYED: CENTRAL,
        f"{SCENES}title/state.rs": "fn a() {}\nfn b() {}\n",
        f"{SCENES}title/tests.rs": "fn a() {}\nfn b() {}\nfn c() {}\n",
        f"{REPLAY}played/ridley.rs": "fn a() {}\n",
        f"{REPLAY}played/ridley/tests.rs": "fn a() {}\n",
        f"{REPLAY}played/zebes.rs": "fn a() {}\nfn b() {}\nfn c() {}\n",
    }
    held = measured(files, {"exceptions.toml": ("comment a.rs", "print b.py")})
    assert counts(held, MODULES) == {
        SCENES: 1,
        "crates/game/src/production/": 1,
        REPLAY: 2,
    }
    assert counts(held, NAMES) == {
        f"{PLAYED} ridley": 3,
        f"{PLAYED} shaft": 0,
        f"{REPLAY} paths": 2,
    }
    assert counts(held, EXCEPTIONS) == {
        "exceptions.toml": 2,
        "tools/exceptions.toml": 0,
    }
    assert counts(held, RATIO) == {REPLAY_LINES: 2000, TEST_LINES: 1500}


def test_a_planted_boss_adds_an_output_and_a_fault_to_the_frame_owner() -> None:
    boss = CENTRAL.replace(
        "Outputs {}", "Outputs {\n    pub kraid: Kraid,\n}"
    ).replace("Hud,", "Hud,\n    Kraid,")
    assert found({PLAYED: boss}) == (
        Change(
            measure=MEMBERS,
            subject=f"{PLAYED} Outputs",
            before=0,
            after=1,
            sites=FrozenList((f"{PLAYED}:8",)),
        ),
        Change(
            measure=MEMBERS,
            subject=f"{PLAYED} Fault",
            before=3,
            after=4,
            sites=FrozenList((f"{PLAYED}:6",)),
        ),
    )


def test_a_planted_room_adds_a_replay_module_and_a_named_path() -> None:
    room = f"{REPLAY}played/shaft_room.rs"
    assert found({room: ""}) == (
        Change(
            measure=MODULES,
            subject=REPLAY,
            before=1,
            after=2,
            sites=FrozenList((room,)),
        ),
        Change(
            measure=NAMES,
            subject=f"{REPLAY} paths",
            before=0,
            after=1,
            sites=FrozenList((room,)),
        ),
    )


def test_a_planted_cut_scene_adds_a_module_to_scenes() -> None:
    scene = f"{SCENES}ending/state.rs"
    assert found({scene: ""}) == (
        Change(
            measure=MODULES,
            subject=SCENES,
            before=1,
            after=2,
            sites=FrozenList((scene,)),
        ),
    )


def test_planted_arithmetic_adds_a_call_and_a_cast_at_its_line() -> None:
    planted = "fn a(x: u16, y: u16) -> bool {\n    x.wrapping_sub(y).cast_signed() < 0\n}\n"
    assert found({CAMERA: planted}) == (
        Change(
            measure=ARITHMETIC,
            subject="crates/clean/camera calls",
            before=0,
            after=2,
            sites=FrozenList((f"{CAMERA}:2",)),
        ),
    )


def test_a_fall_and_a_moved_site_name_no_added_site() -> None:
    moved = {MODEL: f"\n\n{WRAPPING}"}
    base = measured({MODEL: WRAPPING, PLAYED: CENTRAL})
    assert design.changes(base, measured(moved)) == (
        Change(
            measure=MEMBERS,
            subject=f"{PLAYED} Content",
            before=1,
            after=0,
            sites=FrozenList(),
        ),
        Change(
            measure=MEMBERS,
            subject=f"{PLAYED} State",
            before=2,
            after=0,
            sites=FrozenList(),
        ),
        Change(
            measure=MEMBERS,
            subject=f"{PLAYED} Fault",
            before=3,
            after=0,
            sites=FrozenList(),
        ),
        Change(
            measure=MODULES,
            subject="crates/game/src/production/",
            before=1,
            after=0,
            sites=FrozenList(),
        ),
        Change(
            measure=NAMES,
            subject=f"{PLAYED} ridley",
            before=3,
            after=0,
            sites=FrozenList(),
        ),
    )


def test_the_report_names_each_change_and_a_total_above_its_threshold() -> None:
    boss = CENTRAL.replace("Outputs {}", "Outputs { pub kraid: Kraid }")
    head = measured({**BASE, PLAYED: boss})
    rise = design.changes(measured(BASE), head)
    text = design.report(
        rise, head, thresholds={MEMBERS: 6, MODULES: 0}, base="0123456789ab"
    )
    assert "since 012345678\n" in text
    assert f"| members | {PLAYED} Outputs | 0 | 1 | +1 | {PLAYED}:6 |" in text
    assert (
        "`members` totals 7, above the provisional review threshold of 6"
        in text
    )
    assert "modules" not in text
    same = design.report(
        FrozenList(), head, thresholds={MEMBERS: 6}, base="0123456789ab"
    )
    assert same.endswith("No measured count changed.\n")
    held = design.absolute(head, {MEMBERS: 7})
    assert f"| members | {PLAYED} Outputs | 1 |" in held
    assert "`members` totals 7, within" in held


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    files = (
        *BASE.items(),
        (design.LEDGER, LEDGER),
        ("exceptions.toml", EXCEPTION),
    )
    for path, text in files:
        (tmp_path / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (tmp_path / path).write_text(text, encoding="utf-8")
    git(str(tmp_path), "init", "-q", "-b", "main").check_returncode()
    git(str(tmp_path), "add", "-A").check_returncode()
    who = ("-c", "user.name=fixture", "-c", "user.email=fixture@invalid")
    git(str(tmp_path), *who, "commit", "-q", "-m", "base").check_returncode()
    return tmp_path


def test_the_command_reports_every_planted_rise_and_exits_zero(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    summary = repo / "summary.md"
    monkeypatch.setenv(design_command.SUMMARY, str(summary))
    assert design_command.check(repo, "HEAD") == 0
    assert "No measured count changed." in capsys.readouterr().out
    planted = {
        PLAYED: CENTRAL.replace("Hud,", "Hud,\n    Kraid,"),
        f"{REPLAY}played/shaft_room.rs": "",
        f"{SCENES}ending/state.rs": "",
        CAMERA: "fn a(x: u16, y: u16) -> bool { x.wrapping_sub(y) == 0 }\n",
        "exceptions.toml": EXCEPTION * 2,
    }
    for path, text in planted.items():
        (repo / path).parent.mkdir(parents=True, exist_ok=True)
        _ = (repo / path).write_text(text, encoding="utf-8")
    assert design_command.check(repo, "HEAD") == 0
    out = capsys.readouterr().out
    rows = (
        f"| arithmetic | crates/clean/camera calls | 0 | 1 | +1 | {CAMERA}:1 |",
        f"| members | {PLAYED} Fault | 3 | 4 | +1 | {PLAYED}:6 |",
        f"| modules | {SCENES} | 1 | 2 | +1 | {SCENES}ending/state.rs |",
        f"| modules | {REPLAY} | 1 | 2 | +1 | {REPLAY}played/shaft_room.rs |",
        f"| names | {REPLAY} paths | 0 | 1 | +1 | {REPLAY}played/shaft_room.rs |",
        "| exceptions | exceptions.toml | 1 | 2 | +1 | exceptions.toml comment a.rs |",
        "`members` totals 7, above the provisional review threshold of 6",
    )
    assert all(row in out for row in rows)
    assert summary.read_text(encoding="utf-8").endswith(out)
    assert design_command.absolute(repo) == 0
    assert f"| members | {PLAYED} Fault | 4 |" in capsys.readouterr().out


def test_an_unparsed_file_is_refused_and_not_reported(
    repo: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.chdir(repo)
    monkeypatch.setattr("sys.argv", FrozenList(("design", "HEAD")))
    assert design_command.main() == 0
    _ = (repo / "exceptions.toml").write_text("[[exception\n", encoding="utf-8")
    with pytest.raises(SystemExit):
        _ = design_command.main()
    monkeypatch.setattr("sys.argv", FrozenList(("design", "--write")))
    assert design_command.main() == 2
    _ = (repo / design.LEDGER).write_text("invalid = false\n", encoding="utf-8")
    with pytest.raises(SystemExit):
        _ = design_command.absolute(repo)


def test_invalid_rust_stops_the_report(
    repo: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
    summary = repo / "summary.md"
    monkeypatch.chdir(repo)
    monkeypatch.setattr("sys.argv", FrozenList(("design", "HEAD")))
    monkeypatch.setenv(design_command.SUMMARY, str(summary))
    _ = (repo / CAMERA).write_text("fn incomplete(", encoding="utf-8")
    assert design_command.main() != 0
    assert not summary.exists()
