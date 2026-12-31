use super::{DustPlacement, JumpDustArt, NmiBatch, append};
use player::appearance::DustLook;

#[test]
fn clipped_and_held_dust_preserve_the_next_slot_until_a_whole_sprite_uses_it() {
    let mut batch = NmiBatch::default();
    let held = batch.clone();
    append(&mut batch, DustPlacement::None, None).unwrap();
    assert_eq!(batch, held);

    append(&mut batch, DustPlacement::HorizontalOnly { left: 17 }, None).unwrap();
    assert_eq!(batch.oam.low[0].x, 17);
    assert_eq!(batch.sprites.used, held.sprites.used);

    let art = fourth_look_art();
    append(
        &mut batch,
        DustPlacement::SmallSprite {
            left: 19,
            top: 23,
            look: DustLook::Fourth,
        },
        Some(&art),
    )
    .unwrap();
    let sprite = batch.oam.low[0];
    assert_eq!(
        [sprite.x, sprite.y, sprite.tile, sprite.attributes],
        [19, 23, 0xad, 0x24]
    );
    assert_eq!(batch.sprites.used.0, 1);
}

fn fourth_look_art() -> JumpDustArt {
    use core::num::NonZeroU16;
    use data::spritemap::SpriteAttributes;

    JumpDustArt {
        looks: [
            SpriteAttributes::default(),
            SpriteAttributes::default(),
            SpriteAttributes::default(),
            SpriteAttributes::from_word(0x24ad),
        ],
        visits: [
            NonZeroU16::MIN,
            NonZeroU16::MIN,
            NonZeroU16::MIN,
            NonZeroU16::MIN,
        ],
    }
}
