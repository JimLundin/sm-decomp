use super::*;

#[test]
fn an_entry_decodes_its_offsets_size_and_attributes() {
    // The X word includes two extra bits and the large-sprite flag.
    let large = entry([0xFD, 0xA5, 0xE9, 0x74, 0x55]);
    assert_eq!(
        large,
        SpritemapEntry {
            x: -3,
            y: 0xE9,
            size: SpriteSize::Large,
            attributes: SpriteAttributes {
                tile: 0x174,
                palette: 2,
                priority: 1,
                flip_x: true,
                flip_y: false,
            },
        }
    );
    let small = entry([0x11, 0x00, 0x12, 0x34, 0x20]);
    assert_eq!((small.x, small.size), (17, SpriteSize::Small));
}

#[test]
fn a_spritemap_drops_a_partial_entry() {
    let map = decode(&[0x02, 0x00, 0x00, 0x21, 0x38, 0xFF]);
    assert_eq!(map.entries.len(), 1);
    assert_eq!(
        map.entries.first().map(|entry| entry.attributes.word()),
        Some(0x3821)
    );
}
