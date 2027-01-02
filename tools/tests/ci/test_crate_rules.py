from pathlib import PurePosixPath
from typing import Final
lazy from collections.abc import Iterator

import pytest
from std.collections import FrozenList, FrozenOrderedDict

from sm_tools.core.ci.crate_rules import (
    LEGACY_DETAIL,
    catalogue_findings,
    fault_findings,
    source_findings,
)
from sm_tools.shell.interfaces.ci.crate_rules import (
    check_inventory,
    dependencies,
    fixture_findings,
    registry_dependencies,
)
from tests.samples import Sample, rust_text, sample

ASSET: Final = "crates/data/src/assets/scene.rs"
GAME: Final = "crates/game/src/state.rs"
REPLAY: Final = "crates/verify/src/replay.rs"
HER: Final = "Samus naming (no her)"


def rules(text: str, source_name: str = GAME) -> Iterator[str]:
    return (
        found.rule
        for found in source_findings(FrozenOrderedDict((source_name, text)))
    )


def lines(text: str, source_name: str) -> Iterator[int]:
    return (
        found.line
        for found in source_findings(FrozenOrderedDict((source_name, text)))
    )


@pytest.mark.parametrize(
    ("code", "rule"),
    FrozenList(
        (Sample(name="probes"), "rule 4 (no probe or observer)"),
        ("struct Observer;", "rule 4 (no probe or observer)"),
        ("const A: u32 = 0x7E_0AF6;", "rule 5 (no SNES address literal)"),
        (Sample(name="address_wram"), "rule 5 (no SNES address literal)"),
        (Sample(name="address_string"), "rule 5 (no SNES address literal)"),
        (Sample(name="address_banked"), "rule 5 (no SNES address literal)"),
        (Sample(name="address_ppu"), "rule 5 (no SNES address literal)"),
        (Sample(name="address_dma"), "rule 5 (no SNES address literal)"),
        ("#![ expect (clippy::x)]", "K8 (no expect)"),
        ("fn func_80_8000() {}", "K9 (no routine-label names)"),
        (
            Sample(name="split_address"),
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
        ("struct HerPoses;", HER),
        (Sample(name="her_variant"), HER),
        ("struct XHerY;", HER),
        ("fn her_x() {}", HER),
        ("fn cap_behind_her() {}", HER),
        (Sample(name="her_field"), HER),
        ("fn f(her: u8) {}", HER),
        ("const PAD_BELOW_HER: u8 = 0;", HER),
        (
            Sample(name="serde_rename_type"),
            "legacy name (no serde rename or alias)",
        ),
        (
            Sample(name="serde_rename_field"),
            "legacy name (no serde rename or alias)",
        ),
        (
            Sample(name="serde_alias_variant"),
            "legacy name (no serde rename or alias)",
        ),
        (
            Sample(name="serde_rename_deserialize"),
            "legacy name (no serde rename or alias)",
        ),
    ),
)
def test_each_rule_finds_its_form(code: str | Sample, rule: str) -> None:
    text = rust_text(code)
    assert rule in rules(text)


@pytest.mark.parametrize(
    "code",
    FrozenList(
        Sample(name="probed"),
        Sample(name="larger_integer"),
        Sample(name="beyond_dma"),
        "#[expected]",
        "fn my_func_808000() {}",
        "fn loc_8080001() {}",
        "let _ = BusAddress { bank: source.bank, offset };",
        Sample(name="quoted_address"),
        "// make_address(0xb2, 0x8123);",
        "/* fn admit(wram: &[u8]) {} */",
        "let _: [u16; 2] = [0x7e, 0xffff];",
        "fn publish(source: &[u8], wram: Buffer) {}",
        "use render::Colour;\n// struct Colour;\nstruct Colourful;",
        "fn f(other: u8, cipher: u8) {}",
        Sample(name="her_inside_words"),
        Sample(name="her_inside_names"),
        Sample(name="her_in_text"),
        Sample(name="serde_rename_all"),
        Sample(name="other_rename"),
        Sample(name="serde_rename_in_text"),
    ),
)
def test_the_neighbours_of_each_form_pass(code: str | Sample) -> None:
    text = rust_text(code)
    assert FrozenList.of(rules(text)) == FrozenList()


def test_legacy_names_say_how_to_fix_them() -> None:
    code = sample("serde_rename_lines")
    found = source_findings(FrozenOrderedDict((GAME, code)))
    assert FrozenList.of((issue.line, issue.detail) for issue in found) == (
        (2, LEGACY_DETAIL),
    )
    assert LEGACY_DETAIL.endswith(
        "fix: rename the data to the Rust name, or drop the field"
    )


def test_rules_keep_to_their_crates() -> None:
    code = "struct Observer;\nfn f(wram: &[u8]) { let a = 0x2100; }\n#[expect(x)]\nfn g() {}"
    assert (
        FrozenList.of(rules(code, "crates/clean/hud/src/lib.rs"))
        == FrozenList()
    )
    assert FrozenList.of(rules(code, "crates/data/src/lib.rs")) == FrozenList(
        "rule 4 (no probe or observer)",
        "K8 (no expect)",
    )


def test_her_names_are_found_in_every_crate_with_their_fix() -> None:
    found = source_findings(
        FrozenOrderedDict(("crates/clean/hud/src/lib.rs", "mod her_control;"))
    )
    assert FrozenList.of(item.detail for item in found) == FrozenList(
        (
            "her_control: this name says her for Samus; fix: name it samus_… or"
            " player_… (SamusPoses, player_height)"
        ),
    )


def test_her_rule_names_are_found_outside_fences() -> None:
    spec = PurePosixPath("docs/behaviours/interface/interface-hud.md")
    text = """
### HerBlink
### TheIntroStandsHerLeft
### Here
### SamusBlink
```
### OnHerFeet
```
#### Hers
"""
    first, second = catalogue_findings(spec, text=text)
    assert (first.line, second.line, second.rule) == (2, 3, HER)
    assert first.detail == (
        "HerBlink: this name says her for Samus; fix: name it for Samus"
        " (SamusBlink, samus-last-pose)"
    )


def test_her_fault_names_and_their_rules_are_found() -> None:
    text = """
[[fault]]
name = "played-intro-standing-forgets-her-last-pose"
rule = "world-camera/FollowingHer"
case = "intro/her-case"
before = '''name = "her"'''

[[fault]]
name = "played-fades-here-and-there"
rule = "interface-hud/SamusBlink"
"""
    found = FrozenList.of(fault_findings(text))
    assert FrozenList.of((str(item.path), item.line) for item in found) == (
        ("tools/mutants.toml", 3),
        ("tools/mutants.toml", 4),
    )


def test_colour_is_declared_only_by_its_owners() -> None:
    code = sample("colour_declaration")
    assert FrozenList.of(
        lines(code, "crates/clean/hud/src/lib.rs")
    ) == FrozenList(1)
    assert (
        FrozenList.of(lines(code, "crates/clean/render/src/palette.rs"))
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
    assert FrozenList.of(lines(DEBUG, REPLAY)) == FrozenList(3, 20)
    assert (
        FrozenList.of(lines(DEBUG, "crates/verify/src/other.rs"))
        == FrozenList()
    )


def test_replay_debug_text_skips_test_modules_and_files() -> None:
    texts = FrozenOrderedDict[str, str](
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
    )
    assert FrozenList.of(
        found.path for found in source_findings(texts)
    ) == FrozenList(PurePosixPath("crates/verify/src/replay/case.rs"))


WORKSPACE: Final = """{
    "packages": [
        {"id": "path+engine", "name": "engine", "manifest_path": "engine/Cargo.toml"},
        {"id": "path+types", "name": "types", "manifest_path": "types/Cargo.toml"},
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
INHERITED: Final = "[lints]\nworkspace = true\n"


def inventory(data: bytes) -> Iterator[str]:
    def inherited(_: PurePosixPath) -> str:
        return INHERITED

    found = check_inventory(
        WORKSPACE, ledger=data, registry=b"", load=inherited
    )
    return (finding.detail for finding in found)


@pytest.mark.parametrize(
    "text", FrozenList("", "[lints.rust]\nwarnings = 'deny'\n")
)
def test_every_workspace_member_must_inherit_lints(text: str) -> None:
    engine = PurePosixPath("engine/Cargo.toml")

    def load(path: PurePosixPath) -> str:
        return text if path == engine else INHERITED

    found = check_inventory(
        WORKSPACE, ledger=CRATE_TABLE, registry=b"", load=load
    )
    assert FrozenList.of(f.path for f in found) == (engine,)


def test_crate_inventory_matches_workspace_member_edges() -> None:
    assert not FrozenList.of(inventory(CRATE_TABLE))


def test_crate_inventory_requires_a_row_for_each_member() -> None:
    assert FrozenList.of(inventory(b'engine = ["types"]')) == (
        "missing row for types",
    )
    assert FrozenList.of(inventory(CRATE_TABLE + b"gone = []")) == (
        "stale row for gone",
    )


def test_crate_inventory_rejects_missing_and_stale_dependencies() -> None:
    assert FrozenList.of(inventory(b"engine = []\ntypes = []")) == (
        "engine is missing types",
    )
    assert FrozenList.of(
        inventory(b'engine = ["types"]\ntypes = ["engine"]')
    ) == ("types has stale dependency engine",)


@pytest.mark.parametrize(
    "data",
    FrozenList(
        b"invalid",
        b"engine = 12",
        b'engine = ["types", "types"]',
        b"types = []\ntypes = []",
    ),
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
    assert FrozenList.of(lines(text, GAME)) == (3, 4, 5, 6, 8)
    assert (
        FrozenList.of(lines(text, "crates/game/src/exact/vram_map.rs"))
        == FrozenList()
    )
    assert (
        FrozenList.of(lines(text, "crates/game/src/exact/tests.rs"))
        == FrozenList()
    )


def test_crate_rules_reject_raw_video_writes() -> None:
    code = "fn step() { let image = &mut video.memory; image.vram.clear(); }"
    assert FrozenList.of(rules(code)) == FrozenList("video-write")
    assert (
        FrozenList.of(rules(code, "crates/game/src/exact/encode/example.rs"))
        == FrozenList()
    )
    assert (
        FrozenList.of(rules(code, "crates/verify/src/example.rs"))
        == FrozenList()
    )


@pytest.mark.parametrize(
    "code",
    FrozenList(
        Sample(name="asset_address"),
        "struct Scene(pub crate::dma::BusAddress);",
        Sample(name="asset_bytes"),
        "struct Scene(std :: vec :: Vec< /* value */ ::core::primitive::u16>);",
        "struct Scene { upload: alloc::boxed::Box<[u8]> }",
        "struct Scene { upload: Option<std::sync::Arc<[u16]>> }",
        "struct Scene<'a> { upload: std::borrow::Cow<'a, [u8]> }",
        "struct Scene { upload: (Tile, Option<&'static [u8]>) }",
        "struct Scene { upload: [Vec<u8>; 2] }",
    ),
)
def test_asset_struct_fields_refuse_raw_transfers_and_addresses(
    code: str | Sample,
) -> None:
    text = rust_text(code)
    assert FrozenList.of(rules(text, ASSET)) == FrozenList("asset field")


@pytest.mark.parametrize(
    "code",
    FrozenList(
        "fn read(source: RomAddress) -> Vec<u8> { todo!() }",
        "struct Scene { read: fn(RomAddress) -> Vec<u8> }",
        "struct Scene { tiles: Vec<Tile>, tile: [[u8; 8]; 8], key: u16 }",
        "enum Scene { Transfer(Vec<u8>) }",
        "#[cfg(test)] mod tests { struct Example(Vec<u8>); }",
        "#[cfg(test)] struct Scene(Box<[u8]>);",
        "struct Scene { #[cfg(test)] fixture: Vec<u8> }",
        "struct Scene(#[cfg(test)] pub Vec<u8>);",
    ),
)
def test_asset_rule_skips_other_uses(code: str) -> None:
    assert FrozenList.of(rules(code, ASSET)) == FrozenList()


def test_asset_rule_skips_test_files_and_other_crates() -> None:
    texts = FrozenOrderedDict[str, str](
        (ASSET, "#[cfg(test)] mod fixtures;"),
        ("crates/data/src/assets/scene/fixtures.rs", "struct Raw(Vec<u8>);"),
        ("crates/data/src/assets/scene/tests.rs", "struct Raw(Vec<u8>);"),
        ("crates/data/src/assets/scene_tests.rs", "struct Raw(Vec<u8>);"),
        ("crates/import/src/scene.rs", "struct Source(RomAddress);"),
    )
    assert source_findings(texts) == FrozenList()


@pytest.mark.parametrize(
    "code",
    FrozenList(
        "#[derive(Serialize)] struct Saved { pressed: bool }",
        "enum Pose { Hidden(Option<::core::primitive::bool>) }",
        "type State = (u16, [std::primitive::bool; 4]);",
        Sample(name="bool_flag"),
        "fn sample() { let flags = [true, false]; }",
        "fn sample() { let _: [bool; 4] = ready(); }",
        Sample(name="serde_wire_from"),
        '#[cfg_attr(test, serde(try_from = "core :: primitive :: bool"))] struct Pose;',
        'fn sample() { Observation::encoded("state", &u8::from(detected())); }',
        'fn sample() { compare::Observation::unframed("state", &(detected() as i16)); }',
        "fn sample() { bool::deserialize(input); }",
        "fn sample() { <bool as serde::Deserialize>::deserialize(input); }",
        "fn sample() { <bool>::deserialize(input); }",
        "fn sample() { let read = core::primitive::bool::deserialize; }",
    ),
)
def test_named_cases_find_explicit_storage_and_wire_adapters(
    code: str | Sample,
) -> None:
    text = rust_text(code)
    assert FrozenList.of(rules(text, REPLAY)) == ("named case",)


def test_named_cases_allow_predicates_named_wires_and_hardware_words() -> None:
    code = r"""
        enum Publication { Held, Visible }
        #[serde(try_from = "u16", expecting = "bool")]
        struct Reading { mask: u16, publication: Publication }
        fn record(value: u16) {
            Observation::encoded("frame", &Publication::Visible);
            Observation::quantity("distance", i64::from(value));
        }
        type Predicate = fn(u16) -> bool;
        fn ready(word: u16, admits: impl Fn(u16) -> bool) -> bool {
            let has_bits = word != 0;
            has_bits && admits(word)
        }
        fn mask(word: u16, carry: bool) -> u16 {
            word | (u16::from(carry) << 1)
        }
        fn powers() -> Vec<u16> { vec![if true { 1 } else { 2 }] }
        fn serialize_bool(self, value: bool) -> Result<(), Error> { Err(Error) }
        fn collect() -> bool { Local.serialize_bool(false) }
        const MESSAGE: &str = "#[serde(from = \"bool\")]";
    """
    assert not FrozenList.of(rules(code, REPLAY))


def test_named_cases_find_nested_fixture_booleans() -> None:
    fixture = "scenarios/replay/authoring/scene.toml"
    text = """
[[cut]]
outputs = { lamps = ["Lit", true], active = false }
name = "true"
quantity = 1 # false
"""
    found = fixture_findings(FrozenOrderedDict((fixture, text)))
    assert FrozenList.of((issue.path, issue.detail) for issue in found) == (
        (
            PurePosixPath(fixture),
            "cut[0].outputs.lamps[1]: use a named case in the fixture",
        ),
        (
            PurePosixPath(fixture),
            "cut[0].outputs.active: use a named case in the fixture",
        ),
    )


def test_named_cases_report_bad_toml() -> None:
    fixture = "scenarios/replay/sample.toml"
    found = fixture_findings(FrozenOrderedDict((fixture, "value = [true")))
    assert FrozenList.of(issue.path for issue in found) == (
        PurePosixPath(fixture),
    )


def test_the_registry_allowlist_requires_a_reason() -> None:
    with pytest.raises(ValueError, match="serde needs a reason"):
        _ = registry_dependencies(
            b'[[scope]]\nroots = ["game"]\n[scope.packages]\nserde = "  "'
        )


def test_registry_scopes_refuse_unknown_consumers() -> None:
    with pytest.raises(ValueError, match="unknown consumer gam"):
        _ = registry_dependencies(
            b'[[scope]]\nroots = ["gam"]\n[scope.packages]\nserde = "Codec"'
        )


def test_a_second_grant_cannot_shadow_the_first() -> None:
    grant = b'[[scope]]\nroots = ["game"]\n[scope.packages]\nserde = "Codec"\n'
    with pytest.raises(ValueError, match="duplicate package"):
        _ = registry_dependencies(grant + grant)
