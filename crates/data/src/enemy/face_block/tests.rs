use super::GlowColours;
use crate::rom::Rom;

/// The ROM, from `SM_ROM` or the checkout's `rom/sm.smc`; `None` where it isn't present.
fn rom() -> Option<Rom> {
    let path = std::env::var_os("SM_ROM").map_or_else(
        || std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rom/sm.smc"),
        std::path::PathBuf::from,
    );
    let image = std::fs::read(path).ok()?;
    Rom::new(image).ok()
}

#[test]
fn the_glow_rises_and_falls_as_the_bank_log_says() {
    let Some(cartridge) = rom() else {
        return;
    };
    let GlowColours(sets) = GlowColours::load(cartridge.lorom()).unwrap();
    // $A8:E7CC: the first set is the dimmest, the middle two the brightest, and the
    // second half mirrors the first.
    assert_eq!(sets[0], [0x001f, 0x0012, 0x000a, 0x002b]);
    assert_eq!(sets[3], [0x0f3f, 0x01bf, 0x001f, 0x0012]);
    for (rising, falling) in sets.iter().zip(sets.iter().rev()) {
        assert_eq!(rising, falling);
    }
}

#[test]
fn a_short_image_has_no_glow() {
    assert!(GlowColours::load(crate::rom::Lorom::new(&[0; 0x100])).is_err());
}
