use super::ContentFingerprint;
use crate::assets::art::{Colour, Palette, PaletteSet, TileSheet};

#[test]
fn equal_content_has_one_fingerprint_and_a_changed_record_another() {
    let mut palettes = PaletteSet(vec![Palette::default(); 2]);
    let before = ContentFingerprint::of(&palettes);
    assert_eq!(before, ContentFingerprint::of(&palettes.clone()));
    palettes.0[1].0[3] = Colour(0x7fff);
    assert_ne!(before, ContentFingerprint::of(&palettes));
}

#[test]
fn the_fingerprint_digests_the_bytes_alone() {
    // Both encode as a zero length.
    assert_eq!(
        ContentFingerprint::of(&PaletteSet::default()),
        ContentFingerprint::of(&TileSheet::default())
    );
}
