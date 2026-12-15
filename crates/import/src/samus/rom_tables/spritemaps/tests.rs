use super::*;
use crate::rom::Rom;
use crate::samus::rom_tables::records::animation::AnimationFrame;
use crate::samus::rom_tables::records::spritemap::Half;
use data::pose::PoseId;
use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};

fn rom() -> Option<Rom> {
    let path = crate::rom::test_rom_path();
    let image = std::fs::read(path).ok()?;
    Some(Rom::new(image).unwrap())
}

#[test]
fn a_half_adds_the_frame_to_its_poses_first_index() {
    let maps = SamusSpritemaps::new(
        PoseHalves {
            top: Vec::from([SpritemapIndex(1)]),
            bottom: Vec::from([SpritemapIndex(0)]),
        },
        Vec::from([None, Some(0), None]),
        Vec::from([Spritemap::default()]),
        PositionOffsets::default(),
    );
    let top = maps.index(Half::Top, PoseId(0), AnimationFrame(1));
    assert_eq!(top, Some(SpritemapIndex(2)));
    assert_eq!(top.and_then(|index| maps.spritemap(index)), None);
    assert_eq!(
        maps.spritemap(SpritemapIndex(1)),
        Some(&Spritemap::default())
    );
    assert_eq!(maps.spritemap(SpritemapIndex(9)), None);
    assert_eq!(maps.index(Half::Bottom, PoseId(1), AnimationFrame(0)), None);
}

#[test]
fn the_spritemaps_decode_as_the_bank_logs_say() {
    let Some(cartridge) = rom() else {
        return;
    };
    let maps = load(cartridge.lorom()).unwrap();
    let top = maps.index(Half::Top, PoseId(1), AnimationFrame(0)).unwrap();
    let bottom = maps
        .index(Half::Bottom, PoseId(1), AnimationFrame(0))
        .unwrap();
    assert_eq!(
        (top, bottom),
        (SpritemapIndex(0x19A), SpritemapIndex(0x4AA))
    );
    let map = maps.spritemap(top).unwrap();
    assert_eq!(map.entries.len(), 4);
    assert_eq!(
        map.entries.first(),
        Some(&SpritemapEntry {
            x: -7,
            y: 0xF8,
            size: SpriteSize::Large,
            attributes: SpriteAttributes::from_word(0x2800),
        })
    );
    assert_eq!(maps.spritemap(bottom).map(|map| map.entries.len()), Some(3));
    assert!(
        (0..u16::try_from(SPRITEMAP_COUNT).unwrap())
            .filter_map(|index| maps.spritemap(SpritemapIndex(index)))
            .all(|map| map.entries.len() <= 26)
    );
    assert_eq!(maps.offsets.landing[..4], [3, 6, 0, 0]);
    assert_eq!(maps.offsets.transition[..4], [-8, 0, -8, 0]);
    assert_eq!(maps.offsets.drained[..3], [7, 5, -8]);
}
