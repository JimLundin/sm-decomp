lazy from collections.abc import Sequence

import pytest
from ordered.types import FrozenOrderedDict

from sm_tools.ci.core import design
from sm_tools.ci.core.design import (
    ARITHMETIC,
    MEMBERS,
    MODULES,
    PLAYED,
    REWRITE,
)
from sm_tools.ci.shell import design as design_command

MODEL = "crates/clean/projectiles/src/lib.rs"
SCENES = "crates/clean/scenes/src/"
REPLAY = "crates/verify/src/replay/"

WRAPPING = """
fn available(count: u16, cooldown: u16) -> bool {
    // wrapping_sub in a comment
    let text = "cast_signed in a string";
    count.wrapping_sub(5).cast_signed() < 0 && u16::wrapping_add(cooldown, 1) == 1
}
fn plain(count: u16) -> bool { count < 5 && count.saturating_sub(1).cast() == 0 }
#[cfg(test)]
mod tests {
    fn a() { let _ = 1u8.wrapping_add(1).cast_unsigned(); }
}
"""

CENTRAL = """
pub struct State { pub samus: Samus, pub camera: Camera }
pub struct Content { pub ridley: Option<Ridley> }
pub struct Marker;
pub enum Fault { Pose(Pose), Hud, Ridley { ribs: u8 } }
pub struct Outputs {}
fn step() { struct Local { a: u8 } }
"""


def test_arithmetic_counts_wrapping_and_sign_casts_outside_tests_and_text() -> (
    None
):
    assert design.arithmetic(WRAPPING) == 3
    assert design.arithmetic("fn a(x: u8) -> bool { x < 5 }") == 0


def test_members_counts_the_fields_and_variants_of_each_top_level_type() -> (
    None
):
    held = {"State": 2, "Content": 1, "Fault": 3, "Outputs": 0}
    assert design.members(CENTRAL) == held


def test_found_measures_clean_arithmetic_the_frame_owner_and_the_folders() -> (
    None
):
    files = {
        MODEL: WRAPPING,
        "crates/clean/camera/src/lib.rs": "fn a() {}",
        "crates/clean/camera/tests/spec.rs": WRAPPING,
        "crates/game/src/exact/oam.rs": WRAPPING,
        PLAYED: CENTRAL,
        f"{SCENES}title/state.rs": "",
        f"{SCENES}title/tests.rs": "",
        f"{REPLAY}played/intro.rs": "",
        f"{REPLAY}played/zebes.rs": "",
    }
    played = FrozenOrderedDict((
        (f"{PLAYED} Content", 1),
        (f"{PLAYED} Fault", 3),
        (f"{PLAYED} Outputs", 0),
        (f"{PLAYED} State", 2),
    ))
    folders = {SCENES: 1, "crates/game/src/production/": 1, REPLAY: 2}
    assert design.found(files) == {
        ARITHMETIC: {MODEL: 3},
        MEMBERS: played,
        MODULES: folders,
    }
    assert design.found({}).get(MEMBERS) == dict.fromkeys(played, 0)


def held(**counts: int) -> FrozenOrderedDict[str, FrozenOrderedDict[str, int]]:
    return FrozenOrderedDict(((MODULES, FrozenOrderedDict(counts)),))


def every(findings: Sequence[str], text: str) -> bool:
    return bool(findings) and all(text in finding for finding in findings)


def test_the_ledger_matches_the_code_and_only_shrinks() -> None:
    base = held(replay=2)
    check = design.findings
    assert check(base, base, base) == ()
    assert check(base, base, None) == ()
    assert every(
        check(held(replay=3), base, base), "the ledger lists 2. A scene"
    )
    assert every(
        check(held(replay=2, scenes=1), base, base), "does not list it"
    )
    assert every(check(held(replay=1), base, base), f"lower it; {REWRITE}")
    assert check(held(replay=1), held(replay=1), base) == ()
    assert every(check(held(), base, base), f"remove it; {REWRITE}")
    assert every(check(held(replay=3), held(replay=3), base), "only shrinks")
    adds = check(held(replay=2, scenes=1), held(replay=2, scenes=1), base)
    assert every(adds, "the ledger adds scenes")
    assert every(check(base, {}, {}), "does not list it")


def test_the_written_ledger_reads_back_as_its_counts() -> None:
    now = design.found({MODEL: WRAPPING, PLAYED: CENTRAL})
    text = design.written(now)
    assert f'[{ARITHMETIC}]\n"{MODEL}" = 3\n' in text
    assert design_command.parsed(text) == now
    assert design.summary(now) == "design: arithmetic 3, members 6, modules 1\n"
    with pytest.raises(Exception, match="int"):
        _ = design_command.parsed(f'[{MODULES}]\n"a" = "many"\n')
