use super::{MiniMapPower, Selectable, Selection, decode_state, word};
use crate::replay::tests::FixtureWram;

#[test]
#[ignore = "requires independently qualified corrected-origin WRAM"]
fn complete_origin_restore_and_actual_tilemap_preserve_observations() {
    let path = std::env::var_os("SM_FRAME_HUD_WRAM")
        .expect("set SM_FRAME_HUD_WRAM to the qualified HUD capture");
    let wram = std::fs::read(path).expect("reading the qualified HUD capture");
    let state = decode_state(&wram).unwrap();
    let restored: hud::HudState =
        canonical::from_bytes(&canonical::try_to_bytes(&state).unwrap()).unwrap();
    assert_eq!(restored, state);
    let actual = super::tilemap(&restored).unwrap();
    assert_eq!(actual.len(), 192);
    assert!(
        actual == crate::source::HUD_TILEMAP.read(&wram).unwrap(),
        "the actual tilemap matches the captured HUD tilemap"
    );
    let changed_health = FixtureWram::from_bytes(wram.clone())
        .word(0x09c2, state.shown.energy.wrapping_add(1))
        .bytes();
    assert_eq!(decode_state(&changed_health).unwrap(), state);
    assert_refuses_invalid(&wram);
    let selected = FixtureWram::from_bytes(wram)
        .word(0x09d2, 4)
        .word(0x0a04, 4)
        .word(0x05f7, 1)
        .bytes();
    let decoded = decode_state(&selected).unwrap();
    assert_eq!(
        decoded.selection,
        Selection::OneShot(Selectable::GrappleBeam)
    );
    assert_eq!(decoded.mini_map, MiniMapPower::Off);
}

fn assert_refuses_invalid(wram: &[u8]) {
    let low_power = FixtureWram::from_bytes(wram.to_owned())
        .word(0xc608, word(wram, 0xc608).unwrap() & !0x2000)
        .bytes();
    assert_eq!(
        decode_state(&low_power).ok(),
        None,
        "decode_state(&invalid) must be refused"
    );
    let unselected = FixtureWram::from_bytes(wram.to_owned())
        .word(0x09d2, 0)
        .word(0x0a04, 1)
        .bytes();
    assert_eq!(
        decode_state(&unselected).ok(),
        None,
        "decode_state(&invalid) must be refused"
    );
}
