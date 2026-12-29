use super::{
    Lorom, Refused, RomAddress, SpriteAttributes, SpriteSize, SpritemapEntry, entry, load,
};

#[test]
fn an_entry_decodes_its_offsets_size_and_attributes() {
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
                flip: types::Flip::Across,
            },
        }
    );
    let small = entry([0x11, 0x00, 0x12, 0x34, 0x20]);
    assert_eq!((small.x, small.size), (17, SpriteSize::Small));
}

#[test]
fn a_spritemap_requires_the_complete_declared_entries() {
    let at = RomAddress::new(0x80, 0x8000);
    let image = [0x01, 0x00, 0x02, 0x00, 0x00, 0x21, 0x38];
    for size in 2..image.len() {
        assert_eq!(
            load(Lorom::new(image.get(..size).expect("a prefix")), at),
            Err(Refused::new("spritemap", crate::reader::Why::Outside))
        );
    }
    let map = load(Lorom::new(&image), at).unwrap();
    assert_eq!(map.entries.len(), 1);
    assert_eq!(
        map.entries.first().map(|entry| entry.attributes.word()),
        Some(0x3821)
    );
}
