use super::*;

#[test]
fn an_entry_decodes_its_offsets_size_and_attributes() {
    // $92:A072's first entry: X $1F9 with size set and stray bits 9 and 14, Y -8,
    // tile 0, palette 4, priority 2.
    let entry = SpritemapEntry::from_bytes([0xF9, 0xC3, 0xF8, 0x00, 0x28]);
    assert_eq!(
        entry,
        SpritemapEntry {
            x: -7,
            y: 0xF8,
            size: SpriteSize::Large,
            attributes: SpriteAttributes {
                tile: 0,
                palette: 4,
                priority: 2,
                flip_x: false,
                flip_y: false,
            },
        }
    );
    let small = SpritemapEntry::from_bytes([0x0A, 0x00, 0xFD, 0x04, 0x28]);
    assert_eq!((small.x, small.size), (10, SpriteSize::Small));
}

#[test]
fn every_attribute_word_round_trips() {
    for word in 0..=u16::MAX {
        assert_eq!(SpriteAttributes::from_word(word).word(), word);
    }
    let flipped = SpriteAttributes::from_word(0xC1FF);
    assert!(flipped.flip_x && flipped.flip_y);
    assert_eq!(flipped.tile, 0x1FF);
}

#[test]
fn a_spritemap_drops_a_partial_entry() {
    let map = Spritemap::decode(&[0x02, 0x00, 0x00, 0x21, 0x38, 0xFF]);
    assert_eq!(map.entries.len(), 1);
    assert_eq!(
        map.entries.first().map(|entry| entry.attributes.word()),
        Some(0x3821)
    );
}
