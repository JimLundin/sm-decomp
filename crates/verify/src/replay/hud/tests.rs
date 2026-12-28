use super::{MiniMapPower, Selectable, Selection, decode_state, word};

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
        actual
            .iter()
            .eq(crate::source::HUD_TILEMAP.read(&wram).unwrap())
    );
    let mut changed_health = wram.clone();
    changed_health
        .get_mut(0x09c2..0x09c4)
        .unwrap()
        .copy_from_slice(&state.shown.energy.wrapping_add(1).to_le_bytes());
    assert!(decode_state(&changed_health).unwrap().eq(&state));
    for (at, value) in [
        (0xc608_usize, word(&wram, 0xc608).unwrap() & !0x2000),
        (0x09d2, 0),
    ] {
        let mut invalid = wram.clone();
        invalid
            .get_mut(at..at.saturating_add(2))
            .unwrap()
            .copy_from_slice(&value.to_le_bytes());
        if at == 0x09d2 {
            invalid
                .get_mut(0x0a04..0x0a06)
                .unwrap()
                .copy_from_slice(&1_u16.to_le_bytes());
        }
        assert_eq!(
            decode_state(&invalid).ok(),
            None,
            "decode_state(&invalid) must be refused"
        );
    }
    let mut selected = wram;
    selected
        .get_mut(0x09d2..0x09d4)
        .unwrap()
        .copy_from_slice(&4_u16.to_le_bytes());
    selected
        .get_mut(0x0a04..0x0a06)
        .unwrap()
        .copy_from_slice(&4_u16.to_le_bytes());
    selected
        .get_mut(0x05f7..0x05f9)
        .unwrap()
        .copy_from_slice(&1_u16.to_le_bytes());
    let decoded = decode_state(&selected).unwrap();
    assert_eq!(
        decoded.selection,
        Selection::OneShot(Selectable::GrappleBeam)
    );
    assert_eq!(decoded.mini_map, MiniMapPower::Off);
}
