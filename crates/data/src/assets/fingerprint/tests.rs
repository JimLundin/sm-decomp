use super::ContentFingerprint;
use crate::assets::art::{Colour, PaletteSet, ROW_COLOURS, RowColours, TileSheet};

#[test]
fn equal_content_has_one_fingerprint_and_a_changed_record_another() {
    let rows = Vec::from([RowColours::BLACK, RowColours::BLACK]);
    let palettes = PaletteSet::from(rows.clone());
    let before = ContentFingerprint::of(&palettes).unwrap();
    assert_eq!(
        before,
        ContentFingerprint::of(&PaletteSet::from(rows)).unwrap()
    );
    let changed = Vec::from([RowColours::BLACK, row_with(3, Colour::new(0x7fff).unwrap())]);
    assert_ne!(
        before,
        ContentFingerprint::of(&PaletteSet::from(changed)).unwrap()
    );
}

fn row_with(place: usize, colour: Colour) -> RowColours {
    let colours = (0..ROW_COLOURS)
        .map(|slot| if slot == place { colour } else { Colour::BLACK })
        .collect::<Vec<Colour>>();
    RowColours(colours.try_into().expect("one colour per row slot"))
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
    assert_ne!(ContentFingerprint::of(&()).ok(), None);
}
