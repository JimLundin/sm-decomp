use super::{DustPlacement, JumpDustArt, request};
use crate::state::video::NmiBatch;
use player::appearance::DustLook;

#[test]
fn clipped_and_held_dust_preserve_the_next_slot_until_a_whole_sprite_uses_it() {
    let mut batch = NmiBatch::default();
    assert_eq!(request(DustPlacement::None, None).unwrap(), None);
    assert_eq!(
        request(DustPlacement::HorizontalOnly { left: 17 }, None).unwrap(),
        None
    );
    let art = fourth_look_art();
    let dust = request(
        DustPlacement::SmallSprite {
            left: 19,
            top: 23,
            look: DustLook::Fourth,
        },
        Some(&art),
    )
    .unwrap()
    .unwrap();
    let _ = batch
        .compose_frame(
            &data::assets::actors::BASE_COLOURS,
            &render::sprite::SpriteFrameOrder::only(dust.layer),
            &[dust],
        )
        .unwrap();
    let sprite = batch.oam.low[0];
    assert_eq!(
        [sprite.x, sprite.y, sprite.tile, sprite.attributes],
        [19, 23, 0xad, 0x24]
    );
    assert_eq!(batch.sprites.used().count(), 1);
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
