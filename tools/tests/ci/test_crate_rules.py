from pathlib import PurePosixPath
from typing import Final
lazy from collections.abc import Iterator

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.ci.core.crate_rules import inventory_findings, source_findings
from sm_tools.ci.shell.crate_rules import dependencies
from sm_tools.repository.shell.cargo_graph import read_graph

GAME: Final = "crates/game/src/state.rs"
REPLAY: Final = "crates/verify/src/replay.rs"


def rules(text: str, path: str = GAME) -> Iterator[str]:
    return (
        found.rule
        for found in source_findings(FrozenOrderedDict(((path, text),)))
    )


def lines(text: str, path: str) -> Iterator[int]:
    return (
        found.line
        for found in source_findings(FrozenOrderedDict(((path, text),)))
    )


@pytest.mark.parametrize(
    ("code", "rule"),
    FrozenList((
        ("let probes = 1;", "rule 4 (no probe or observer)"),
        ("struct Observer;", "rule 4 (no probe or observer)"),
        ("const A: u32 = 0x7E_0AF6;", "rule 5 (no SNES address literal)"),
        ("let a = 0x7f1234;", "rule 5 (no SNES address literal)"),
        ('let s = "at $80:8000";', "rule 5 (no SNES address literal)"),
        ("let a = 0x9F_8000;", "rule 5 (no SNES address literal)"),
        ("let a = 0x2100;", "rule 5 (no SNES address literal)"),
        ("let a = 0x4372;", "rule 5 (no SNES address literal)"),
        ("#![ expect (clippy::x)]", "K8 (no expect)"),
        ("fn func_80_8000() {}", "K9 (no routine-label names)"),
        (
            "make_address(0xb2, 0x8123);",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "make_address(0xb2_u8, /* Offset. */\n 0x81_23_u16);",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "BusAddress {\n bank: 0x7e, offset };",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "BusAddress {\n offset: 0x8123, bank };",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "data::dma::BusAddress { bank: 0, offset };",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "BusAddress { bank: (0x7e), offset: (0x9000) };",
            "rule 5 (no split SNES address literal)",
        ),
        (
            "[make_address(0x7e, 0x9000)];",
            "rule 5 (no split SNES address literal)",
        ),
        ("fn admit(wram: &[u8]) {}", "rule 5 (no raw WRAM slice)"),
        (
            "fn admit(low_wram: Option<\n &'a [u8]>) {}",
            "rule 5 (no raw WRAM slice)",
        ),
        (
            "fn admit(wram_bank: &mut [u8; PAGE]) {}",
            "rule 5 (no raw WRAM slice)",
        ),
        (
            "fn admit(wram: std::option::Option<&[u8]>) {}",
            "rule 5 (no raw WRAM slice)",
        ),
        ("pub(super) struct r#Colour;", "Colour"),
    )),
)
def test_each_rule_finds_its_form(code: str, rule: str) -> None:
    assert rule in rules(code)


@pytest.mark.parametrize(
    "code",
    FrozenList((
        "let probed = 1;",
        "let a = 0x7E12345;",
        "let a = 0x4380;",
        "#[expected]",
        "fn my_func_808000() {}",
        "fn loc_8080001() {}",
        "let _ = BusAddress { bank: source.bank, offset };",
        'let _ = "BusAddress { bank: 0x7e, offset }";',
        "// make_address(0xb2, 0x8123);",
        "/* fn admit(wram: &[u8]) {} */",
        "let _: [u16; 2] = [0x7e, 0xffff];",
        "fn publish(source: &[u8], wram: Buffer) {}",
        "use render::Colour;\n// struct Colour;\nstruct Colourful;",
    )),
)
def test_the_neighbours_of_each_form_pass(code: str) -> None:
    assert FrozenList(rules(code)) == FrozenList()


def test_rules_keep_to_their_crates() -> None:
    code = "struct Observer;\nfn f(wram: &[u8]) { let a = 0x2100; }\n#[expect(x)]\nfn g() {}"
    assert (
        FrozenList(rules(code, "crates/clean/hud/src/lib.rs")) == FrozenList()
    )
    assert FrozenList(rules(code, "crates/data/src/lib.rs")) == FrozenList((
        "rule 4 (no probe or observer)",
        "K8 (no expect)",
    ))


def test_colour_is_declared_only_by_its_owners() -> None:
    code = "struct /* ... */\nColour(u16);"
    assert FrozenList(lines(code, "crates/clean/hud/src/lib.rs")) == FrozenList((
        1,
    ))
    assert (
        FrozenList(lines(code, "crates/clean/render/src/palette.rs"))
        == FrozenList()
    )


DEBUG: Final = r"""
fn observe(pose: Pose) -> Observation {
    part("movement.pose", format!("{pose:?}"))
}
fn label(event: Event) -> String {
    format!("progress.events.{event} {{x:?}} {:04x}")
}
fn failure_text(fault: &impl Debug) -> String {
    format!("{fault:?}")
}
// format!("{commented:?}")
#[cfg(test)]
mod tests {
    fn shown(x: X) { assert!(x.ok(), "{x:?}"); }
}
#[test]
fn checked() { assert_eq!(a, b, "{a:?}"); }
fn after(why: Why) -> Outcome {
    data_failure(None, &format!(
        "intake {why:>4?}",
    ))
}
#[cfg(test)]
mod authored;
"""


def test_replay_debug_text_is_found_outside_tests_and_failure_text() -> None:
    assert FrozenList(lines(DEBUG, REPLAY)) == FrozenList((3, 20))
    assert (
        FrozenList(lines(DEBUG, "crates/verify/src/other.rs")) == FrozenList()
    )


def test_replay_debug_text_skips_test_modules_and_files() -> None:
    texts = FrozenOrderedDict[str, str]((
        (REPLAY, "#[cfg(test)]\nmod authored;\n"),
        (
            "crates/verify/src/replay/authored.rs",
            'fn a() { format!("{x:?}"); }',
        ),
        (
            "crates/verify/src/replay/authored/deep.rs",
            'fn a() { format!("{x:?}"); }',
        ),
        (
            "crates/verify/src/replay/case/tests.rs",
            'fn a() { format!("{x:?}"); }',
        ),
        ("crates/verify/src/replay/case.rs", 'fn a() { format!("{x:?}"); }'),
    ))
    assert FrozenList(
        found.path for found in source_findings(texts)
    ) == FrozenList((PurePosixPath("crates/verify/src/replay/case.rs"),))


WORKSPACE: Final = """{
    "packages": [
        {"id": "path+engine", "name": "engine"},
        {"id": "path+types", "name": "types"},
        {"id": "registry+types", "name": "types"}
    ],
    "workspace_members": ["path+engine", "path+types"],
    "resolve": {"nodes": [
        {"id": "path+engine", "deps": [{"pkg": "path+types"}]},
        {"id": "path+types", "deps": [{"pkg": "registry+types"}]},
        {"id": "registry+types", "deps": []}
    ]}
}"""

CRATE_TABLE: Final = b'engine = ["types"]\ntypes = []\n'


def inventory(data: bytes) -> Iterator[str]:
    found = inventory_findings(read_graph(WORKSPACE), table=dependencies(data))
    return (finding.detail for finding in found)


def test_crate_inventory_matches_workspace_member_edges() -> None:
    assert not FrozenList(inventory(CRATE_TABLE))


def test_crate_inventory_requires_a_row_for_each_member() -> None:
    assert FrozenList(inventory(b'engine = ["types"]')) == (
        "missing row for types",
    )
    assert FrozenList(inventory(CRATE_TABLE + b"gone = []")) == (
        "stale row for gone",
    )


def test_crate_inventory_rejects_missing_and_stale_dependencies() -> None:
    assert FrozenList(inventory(b"engine = []\ntypes = []")) == (
        "engine is missing types",
    )
    assert FrozenList(inventory(b'engine = ["types"]\ntypes = ["engine"]')) == (
        "types has stale dependency engine",
    )


@pytest.mark.parametrize(
    "data",
    FrozenList((
        b"invalid",
        b"engine = 12",
        b'engine = ["types", "types"]',
        b"types = []\ntypes = []",
    )),
)
def test_an_unreadable_crate_inventory_is_an_error(data: bytes) -> None:
    with pytest.raises(ValueError, match="crate-dependencies"):
        _ = dependencies(data)


def test_vram_placement_is_owned_by_the_map() -> None:
    text = """
fn install() {
    let base = crate::state::video::VramWord(/* tile page */ (0x6000));
    let start = VramWord(0);
    let span = 0x5_880..0x6000;
    let end = ..0x7200;
    let offset = VramWord(word & 0x7fff);
    let calculated = VramWord((0x6000 + word) & 0x7fff);
}
#[cfg(test)]
mod tests {
    const EXPECTED: VramWord = VramWord(0x7220);
}
"""
    assert FrozenList(lines(text, GAME)) == (3, 4, 5, 6, 8)
    assert (
        FrozenList(lines(text, "crates/game/src/exact/vram_map.rs"))
        == FrozenList()
    )
    assert (
        FrozenList(lines(text, "crates/game/src/exact/tests.rs"))
        == FrozenList()
    )


def test_crate_rules_reject_raw_video_writes() -> None:
    code = "fn step() { let image = &mut video.memory; image.vram.clear(); }"
    assert FrozenList(rules(code)) == FrozenList(("video-write",))
    assert (
        FrozenList(rules(code, "crates/game/src/exact/encode/example.rs"))
        == FrozenList()
    )
    assert (
        FrozenList(rules(code, "crates/verify/src/example.rs")) == FrozenList()
    )
