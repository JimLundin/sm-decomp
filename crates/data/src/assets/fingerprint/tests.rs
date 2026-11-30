use super::ContentFingerprint;
use crate::assets::art::{BLACK_ROW, Colour, PaletteSet, TileSheet};

#[test]
fn equal_content_has_one_fingerprint_and_a_changed_record_another() {
    let mut rows = vec![BLACK_ROW; 2];
    let palettes = PaletteSet::from(rows.clone());
    let before = ContentFingerprint::of(&palettes);
    assert_eq!(
        before,
        ContentFingerprint::of(&PaletteSet::from(rows.clone()))
    );
    rows[1].0[3] = Colour::new(0x7fff).unwrap();
    assert_ne!(before, ContentFingerprint::of(&PaletteSet::from(rows)));
}

#[test]
fn the_fingerprint_digests_the_bytes_alone() {
    // Both encode as a zero length.
    assert_eq!(
        ContentFingerprint::of(&PaletteSet::default()),
        ContentFingerprint::of(&TileSheet::default())
    );
}
