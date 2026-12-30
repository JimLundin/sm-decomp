use super::{PoseHalves, PositionOffsets, SPRITEMAP_COUNT, SamusSpritemaps, SpritemapIndex, load};
use crate::samus::rom_tables::records::animation::AnimationFrame;
use crate::samus::rom_tables::records::spritemap::Half;
use data::pose::PoseId;
use data::spritemap::{SpriteAttributes, SpriteSize, Spritemap, SpritemapEntry};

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
#[ignore = "requires the player's ROM"]
fn the_spritemaps_decode_as_the_bank_logs_say() {
    let cartridge = crate::rom::required_rom();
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
    assert_eq!(
        maps.spritemap(bottom).map(|sprite| sprite.entries.len()),
        Some(3)
    );
    assert_eq!(
        (0..u16::try_from(SPRITEMAP_COUNT).unwrap())
            .filter_map(|index| maps.spritemap(SpritemapIndex(index)))
            .position(|sprite| sprite.entries.len() > 26),
        None
    );
    check_offsets(&maps.offsets);
}

fn check_offsets(offsets: &PositionOffsets) {
    assert!(
        offsets.landing.get(..4) == Some([3, 6, 0, 0].as_slice()),
        "the landing offsets begin as the bank log says"
    );
    assert!(
        offsets.transition.get(..4) == Some([-8, 0, -8, 0].as_slice()),
        "the transition offsets begin as the bank log says"
    );
    assert!(
        offsets.drained.get(..3) == Some([7, 5, -8].as_slice()),
        "the drained offsets begin as the bank log says"
    );
}
