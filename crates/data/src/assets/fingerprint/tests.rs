use super::ContentFingerprint;
use crate::assets::art::{BLACK_ROW, Colour, PaletteSet, TileSheet};

#[test]
fn equal_content_has_one_fingerprint_and_a_changed_record_another() {
    let mut rows = Vec::from([BLACK_ROW, BLACK_ROW]);
    let palettes = PaletteSet::from(rows.clone());
    let before = ContentFingerprint::of(&palettes).unwrap();
    assert_eq!(
        before,
        ContentFingerprint::of(&PaletteSet::from(rows.clone())).unwrap()
    );
    rows[1].0[3] = Colour::new(0x7fff).unwrap();
    assert_ne!(
        before,
        ContentFingerprint::of(&PaletteSet::from(rows)).unwrap()
    );
}

#[test]
fn the_fingerprint_digests_the_bytes_alone() {
    assert_eq!(
        ContentFingerprint::of(&PaletteSet::default()).unwrap(),
        ContentFingerprint::of(&TileSheet::default()).unwrap()
    );
}

#[test]
fn a_refused_value_has_no_fingerprint() {
    #[derive(serde::Serialize)]
    struct Content {
        present: u16,
        #[serde(skip_serializing_if = "Option::is_none")]
        absent: Option<u8>,
    }

    let refused = Content {
        present: 7,
        absent: None,
    };
    assert_eq!(
        ContentFingerprint::of(&refused).ok(),
        None,
        "ContentFingerprint::of(&refused) must fail"
    );
    assert!(ContentFingerprint::of(&()).is_ok());
}
