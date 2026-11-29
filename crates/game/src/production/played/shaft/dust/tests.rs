use super::*;

#[test]
fn dust_state_has_the_pinned_canonical_shape() {
    assert_eq!(
        canonical::model::pin_holds::<crate::state::owned::AppearancePin>(),
        Ok(())
    );
}

#[test]
fn clipped_and_held_dust_preserve_the_next_slot_until_a_whole_sprite_uses_it() {
    use core::num::NonZeroU16;
    use data::spritemap::SpriteAttributes;

    let mut batch = NmiBatch::default();
    let held = batch.clone();
    append(&mut batch, Placement::None, None).unwrap();
    assert_eq!(batch, held);

    append(&mut batch, Placement::HorizontalOnly { left: 17 }, None).unwrap();
    assert_eq!(batch.oam.low[0].x, 17);
    assert_eq!(batch.sprites, held.sprites);

    let art = WallJumpDustArt {
        looks: [
            SpriteAttributes::default(),
            SpriteAttributes::default(),
            SpriteAttributes::default(),
            SpriteAttributes::from_word(0x24ad),
        ],
        visits: [NonZeroU16::MIN; 4],
    };
    append(
        &mut batch,
        Placement::SmallSprite {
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
    assert_eq!(batch.sprites.0.0, 1);
}
