from pathlib import PurePosixPath
from typing import Final, final
lazy from collections.abc import Callable, Iterator
lazy from pathlib import Path

import pytest
from std.collections import FrozenList, FrozenOrderedDict, FrozenOrderedSet
from std.record import record
lazy from std.collections import OrderedMapping, OrderedSequence

import sm_tools.shell.interfaces.ci.game_boundary
import sm_tools.shell.interfaces.ci.literals
from sm_tools.core.ci import game_boundary, literals
from sm_tools.core.ci.literals import MOVE, REWRITE, Key, Sighting
from sm_tools.core.repository.rust import holds_tests
from sm_tools.shell.interfaces.ci.game_boundary import parsed
from sm_tools.shell.interfaces.git import git

PRODUCTION: Final = "crates/game/src/production/"
PLAYED: Final = f"{PRODUCTION}played.rs"
NEW: Final = f"{PRODUCTION}fade.rs"
BRIDGE: Final = "crates/game/src/samus_appearance_bridge/import.rs"
NONE: Final = FrozenOrderedSet[tuple[str, int]]()

DECIDING: Final = """
fn step(x: u8, list: &[u8]) -> u8 {
    let kept: Vec<u8> = list.to_vec();
    if x >= 128 { return 0 }
    for item in list { let _ = item; }
    while false {}
    loop { break }
    let y = match x { 0 => 1, _ => 2 };
    let z = matches!(y, 1 | 2) && x != 3 && x == 4 && x <= 5;
    let mut s = 1; s >>= 1; s <<= 1;
    // if 7 >= 8 in a comment
    let t = "if 9 == 10";
    y
}
impl<T> Trait for Kind<T> where T: for<'a> Fn(&'a u8) {}
#[cfg(test)]
mod tests {
    fn a() { if true {} }
}
#[test]
fn b() { assert!(1 == 1); }
#[cfg(test)]
mod more;
fn after(a: u8, b: Option<Vec<u8>>) -> bool { a > 2 && b.is_some() || a < 1 }
fn wrapped(a: u8) -> bool {
    a.saturating_add(1)
        > 2
}
fn generic() -> Result<
    u8,
> {
    assert!(x < y && y > z && Vec::<u8>::new().is_empty());
}
"""

NUMBERED: Final = """
impl Arrival {
    const MUSIC_WAITS: u8 = 20;
    pub const fn step(self, x: &'static str) -> [u8; 4] {
        let s = "7 in a string"; let r = br"8 raw"; let c = '9'; let b = b'\\x0A';
        // 10 in a comment
        /* 11 /* nested */ 12 */
        let t = self.0 + 1 + 0u8 + 1_u16 + 0x01;
        for i in 0..32 { t = t.max(2.5) }
    }
}
const LAYOUT: [[u8; 2]; 2] = [[3, 4], [5, 6]];
#[cfg(test)]
mod tests {
    #[test]
    fn a() { assert_eq!(f(), 99); }
}
#[cfg(test)]
mod more;
fn after() { let x = 77; }
impl<'a, T> Trait<'a> for Kind<T> where T: Copy { fn get(&self) -> u8 { 9 } }
const A: u8 = { r##"5 "# 6"##; 7 };
"""


def test_a_decision_is_a_branch_a_loop_an_arm_or_a_comparison() -> None:
    lines = (4, 4, 5, 6, 7, 8, 8, 9, 9, 9, 9, 24, 24, 27, 32, 32)
    assert game_boundary.decisions(DECIDING) == lines


def test_the_platform_is_the_loader_the_loop_the_encoders_and_the_outputs() -> (
    None
):
    inside = "lib.rs content/rooms.rs production/systems/bus.rs world.rs exact/oam.rs"
    outputs = (
        "commit.rs intent.rs state/video.rs state/video_flags.rs state/sram.rs"
    )
    outside = (
        "production.rs production/world.rs state/owned.rs exactly.rs framed.rs"
    )
    phrases = f"{inside} {outputs}".split()
    assert all(map(game_boundary.platform, phrases))
    other_phrases = outside.split()
    assert not any(map(game_boundary.platform, other_phrases))


def found(
    **modules: OrderedSequence[int],
) -> OrderedMapping[str, OrderedSequence[int]]:
    return FrozenOrderedDict.of_pairs(
        (f"{PRODUCTION}{n}.rs", v) for n, v in modules.items()
    )


def ledger(**modules: int) -> OrderedMapping[str, int]:
    return FrozenOrderedDict.of_pairs(
        (f"{PRODUCTION}{n}.rs", v) for n, v in modules.items()
    )


def every(findings: OrderedSequence[str], text: str) -> bool:
    return bool(findings) and all(text in finding for finding in findings)


def test_the_ledger_matches_the_code() -> None:
    base = ledger(played=2)
    added = FrozenOrderedSet((PLAYED, 12))
    check = game_boundary.findings
    initial = found(played=FrozenList(3, 9))
    assert (
        check(
            initial,
            added=NONE,
            ledger=base,
            at_base=base,
        )
        == ()
    )
    with_fade = found(played=FrozenList(3, 9), fade=FrozenList())
    assert every(
        check(
            with_fade,
            added=NONE,
            ledger=base,
            at_base=base,
        ),
        NEW,
    )
    expanded = found(played=FrozenList(3, 9, 12))
    assert every(
        check(
            expanded,
            added=added,
            ledger=base,
            at_base=base,
        ),
        "lines 12.",
    )
    reduced = found(played=FrozenList(3))
    assert every(
        check(
            reduced,
            added=NONE,
            ledger=base,
            at_base=base,
        ),
        "lower it",
    )
    assert (
        check(
            reduced,
            added=NONE,
            ledger=ledger(played=1),
            at_base=base,
        )
        == ()
    )
    removed = check(
        FrozenOrderedDict[str, OrderedSequence[int]](),
        added=NONE,
        ledger=base,
        at_base=base,
    )
    assert every(
        removed,
        "remove it",
    )
    raised = check(
        expanded,
        added=NONE,
        ledger=ledger(played=3),
        at_base=base,
    )
    assert raised == ()
    adds = check(
        with_fade,
        added=NONE,
        ledger=ledger(played=2, fade=0),
        at_base=base,
    )
    assert every(adds, "ledger adds")


def test_the_written_ledger_counts_each_module_including_zero() -> None:
    current = found(played=FrozenList(3, 9), fade=FrozenList())
    text = game_boundary.written(current)
    assert parsed(text) == ledger(fade=0, played=2)
    with pytest.raises(SystemExit):
        _ = parsed(f'["{PLAYED}"]\ndecisions = 2\nleaks = []\n')


def test_each_literal_is_named_by_its_items_and_tests_zero_and_one_are_left_out() -> (
    None
):
    step = "impl Arrival::fn step"
    layout = FrozenList.of(
        (12, "const LAYOUT", spelling) for spelling in "223456"
    )
    assert FrozenList.of(
        (seen.line, seen.key.item, seen.key.spelling)
        for seen in literals.literals("a.rs", NUMBERED)
    ) == (
        (3, "impl Arrival::const MUSIC_WAITS", "20"),
        (4, step, "4"),
        (8, step, "0x01"),
        (9, step, "32"),
        (9, step, "2.5"),
        *layout,
        (20, "fn after", "77"),
        (21, "impl<'_,T>Trait<'_>for Kind<T>::fn get", "9"),
        (22, "const A", "7"),
    )


def test_the_literal_scope_includes_outer_bridges_and_leaves_out_encoding_and_state() -> (
    None
):
    inside = "samus_appearance_bridge/import.rs weapons_projectiles_bridge.rs exact_adapter.rs"
    outside = "exact.rs exact/tilemap.rs state.rs state/video.rs bridge/tests/clips.rs"
    game = "crates/game/src/"
    assert all(literals.covered(game + path) for path in inside.split())
    assert not any(literals.covered(game + path) for path in outside.split())


def seen(item: str, spelling: str, *lines: int) -> Iterator[Sighting]:
    return (
        Sighting(
            key=Key(path=PurePosixPath("a.rs"), item=item, spelling=spelling),
            line=n,
        )
        for n in lines
    )


def counted(item: str, spelling: str, count: int) -> tuple[Key, int]:
    return Key(path=PurePosixPath("a.rs"), item=item, spelling=spelling), count


def listed(*rows: tuple[Key, int]) -> FrozenOrderedDict[Key, int]:
    return FrozenOrderedDict(source=rows)


def test_a_new_literal_fails_on_its_added_line_and_the_ledger_holds_the_rest() -> (
    None
):
    now = (*seen("fn a", "20", 3, 9), *seen("fn b", "7", 12))
    held = listed(counted("fn a", "20", 1), counted("fn b", "7", 1))
    added = FrozenOrderedSet(("a.rs", 9), ("a.rs", 12))
    new = (
        f"literal: a.rs:9: `20` in `fn a` is new behaviour: {MOVE}. If the line"
        f" only moved, {REWRITE}"
    )
    assert literals.findings(
        FrozenList.of(now), added, listed=held, at_base=held
    ) == (new,)


def test_the_ledger_lowers_with_the_code_and_never_grows() -> None:
    now = FrozenList.of(seen("fn a", "20", 3))
    grown = listed(counted("fn a", "20", 1), counted("fn c", "5", 1))
    at_base = listed(counted("fn a", "20", 1))
    lower = f"literal ledger: a.rs: `fn c` holds 0 `5` and the ledger lists 1: lower it; {REWRITE}"
    only = f"literal ledger: lists `5` 1 times, 0 at the base: the ledger only shrinks; {MOVE}"
    assert literals.findings(now, NONE, listed=grown, at_base=at_base) == (
        lower,
        only,
    )
    assert literals.findings(now, NONE, listed=at_base, at_base=at_base) == ()


def test_the_written_ledger_reads_back_as_its_counts() -> None:
    counts = listed(
        counted("fn a", "20", 2),
        counted("fn a", "7", 1),
        counted("fn b", "7", 1),
    )
    assert '"fn a" = { "20" = 2, "7" = 1 }' in literals.written(counts)
    rows = FrozenOrderedDict.of({
        "a.rs": FrozenOrderedDict.of({
            "fn a": FrozenOrderedDict.of({"20": 2, "7": 1}),
            "fn b": FrozenOrderedDict.of({"7": 1}),
        })
    })
    assert literals.flat(rows) == counts


def test_test_files_are_named_tests_or_end_in_tests_or_sit_under_a_tests_directory() -> (
    None
):
    tests = "played/tests.rs tests/weapons.rs samus/getaway_tests.rs"
    assert all(holds_tests(PRODUCTION + path) for path in tests.split())
    assert not holds_tests(f"{PRODUCTION}played/contests.rs")


@pytest.fixture
def repo(tmp_path: Path) -> Path:
    (tmp_path / BRIDGE).parent.mkdir(parents=True)
    (tmp_path / "tools/ledgers").mkdir(parents=True)
    _ = (tmp_path / BRIDGE).write_text("const BRANCH_SPIN: usize = 0x01;\n")
    git(str(tmp_path), "init", "-q", "-b", "main").check_returncode()
    assert (
        sm_tools.shell.interfaces.ci.literals.write(tmp_path)
        == sm_tools.shell.interfaces.ci.game_boundary.write(tmp_path)
        == 0
    )
    git(str(tmp_path), "add", "-A").check_returncode()
    who = ("-c", "user.name=fixture", "-c", "user.email=fixture@invalid")
    git(str(tmp_path), *who, "commit", "-q", "-m", "base").check_returncode()
    return tmp_path


def test_an_added_bridge_literal_fails_even_after_rewriting_the_ledger(
    repo: Path,
) -> None:
    check = sm_tools.shell.interfaces.ci.literals.check
    assert check(repo, "HEAD") == 0
    spin = "const BRANCH_SPIN: usize = 0x01;\n"
    _ = (repo / BRIDGE).write_text(
        f"{spin}const BRANCH_SCREW_ATTACK: usize = 0x15;\n"
    )
    assert check(repo, "HEAD") == 1
    assert sm_tools.shell.interfaces.ci.literals.write(repo) == 0
    assert check(repo, "HEAD") == 1
    _ = (repo / BRIDGE).write_text("")
    assert check(repo, "HEAD") == 1
    assert sm_tools.shell.interfaces.ci.literals.write(repo) == 0
    assert check(repo, "HEAD") == 0


@final
@record
class Plant:
    path: PurePosixPath
    text: str
    first: str
    after_write: str


PLANTS: Final = (
    Plant(
        path=PurePosixPath(NEW),
        text="pub fn fade() {}\n",
        first="outside game's platform",
        after_write="ledger adds",
    ),
)


@pytest.mark.parametrize("plant", PLANTS)
def test_game_boundary_fails_on_a_plant_even_after_rewriting_the_ledger(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
    plant: Plant,
) -> None:
    path = plant.path
    assert sm_tools.shell.interfaces.ci.game_boundary.check(repo, "HEAD") == 0
    (repo / path).parent.mkdir(parents=True, exist_ok=True)
    _ = (repo / path).write_text(plant.text)
    assert sm_tools.shell.interfaces.ci.game_boundary.check(repo, "HEAD") == 1
    assert plant.first in capsys.readouterr().out
    assert sm_tools.shell.interfaces.ci.game_boundary.write(repo) == 0
    assert sm_tools.shell.interfaces.ci.game_boundary.check(repo, "HEAD") == 1
    assert plant.after_write in capsys.readouterr().out


def test_an_added_decision_passes_once_the_ledger_is_rewritten(
    repo: Path,
    capsys: pytest.CaptureFixture[str],
) -> None:
    check = sm_tools.shell.interfaces.ci.game_boundary.check
    _ = (repo / BRIDGE).write_text("fn spin(x: u8) -> bool { x == 0 }\n")
    assert check(repo, "HEAD") == 1
    assert "lines 1." in capsys.readouterr().out
    assert sm_tools.shell.interfaces.ci.game_boundary.write(repo) == 0
    assert check(repo, "HEAD") == 0


@pytest.mark.parametrize(
    ("ledger", "check"),
    FrozenList(
        (literals.LEDGER, sm_tools.shell.interfaces.ci.literals.check),
        (
            game_boundary.LEDGER,
            sm_tools.shell.interfaces.ci.game_boundary.check,
        ),
    ),
)
def test_a_malformed_working_ledger_exits_cleanly(
    repo: Path,
    ledger: str,
    check: Callable[[Path, str], int],
) -> None:
    _ = (repo / ledger).write_text("invalid = false\n", encoding="utf-8")
    with pytest.raises(SystemExit):
        _ = check(repo, "HEAD")


def test_an_unreadable_historical_ledger_exits_cleanly(repo: Path) -> None:
    path = game_boundary.LEDGER
    _ = (repo / path).write_bytes(b"\xff")
    git(str(repo), "add", "--", path).check_returncode()
    tree = git(str(repo), "write-tree").stdout.strip()
    git(str(repo), "restore", "--source=HEAD", "--", path).check_returncode()
    with pytest.raises(SystemExit):
        _ = sm_tools.shell.interfaces.ci.game_boundary.check(repo, tree)
