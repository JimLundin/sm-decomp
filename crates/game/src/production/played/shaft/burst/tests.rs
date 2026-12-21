use super::*;
use crate::production::played::station::ActorFault;
use data::spritemap::SpriteSize;

#[test]
fn the_pool_codec_retains_waiting_and_showing_slots_and_rejects_stale_frames() {
    use actors::{effect::ActiveEffect, shaft::picture::RoomPoint};
    use core::num::NonZeroU16;
    use types::program::{At, Cursor, StepIndex, Times, clip};

    #[derive(Serialize)]
    struct LegacyEffectSlots([Option<ActiveEffect>; 18]);

    let picture = || Picture {
        hold: NonZeroU16::MIN,
        sprites: data::spritemap::Spritemap::default(),
    };
    let art = BurstArt::new(ShaftBurst {
        smoke: core::array::from_fn(|_| picture()),
        small_explosion: core::array::from_fn(|_| picture()),
    })
    .unwrap();
    let burst = Burst {
        kind: BurstKind::Smoke,
        centre: RoomPoint { x: 20, y: 30 },
    };
    let mut saved = ShaftEffects {
        art: Some(art.fingerprint),
        ..ShaftEffects::default()
    };
    let mut places = *saved.slots.places();
    places[17] = Some(ActiveEffect {
        burst,
        cursor: clip::START,
    });
    places[2] = Some(ActiveEffect {
        burst,
        cursor: Cursor {
            at: At::On(StepIndex(3)),
            ..clip::START
        },
    });
    saved.slots = places.into();
    let legacy = canonical::try_to_bytes(&LegacyEffectSlots(places)).unwrap();
    assert_eq!(canonical::try_to_bytes(&saved.slots).unwrap(), legacy);
    assert_eq!(
        canonical::from_bytes::<EffectSlots>(&legacy),
        Ok(saved.slots.clone())
    );
    let restored: ShaftEffects =
        canonical::from_bytes(&canonical::try_to_bytes(&saved).unwrap()).unwrap();
    assert_eq!(restored, saved);
    assert_eq!(restored.validate(Some(&art)), Ok(()));
    let wrong_art = Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT);
    assert_eq!(restored.validate(None), Err(wrong_art));
    let foreign = ShaftEffects {
        art: Some(ContentFingerprint(art.fingerprint.0 ^ 1)),
        ..restored
    };
    assert_eq!(foreign.validate(Some(&art)), Err(wrong_art));

    let too_long = Frames::new(2).unwrap();
    for cursor in [
        Cursor {
            at: At::On(StepIndex(4)),
            ..clip::START
        },
        Cursor {
            at: At::On(StepIndex(3)),
            hold: too_long,
            counter: None,
        },
        Cursor {
            at: At::Before(StepIndex(1)),
            ..clip::START
        },
        Cursor {
            hold: too_long,
            ..clip::START
        },
        Cursor {
            counter: Times::new(1),
            ..clip::START
        },
    ] {
        places[2] = Some(ActiveEffect { burst, cursor });
        saved.slots = places.into();
        assert_eq!(
            saved.validate(Some(&art)),
            Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
        );
    }
}

#[test]
fn room_effects_hide_vertical_overruns_without_reordering_pieces() {
    use crate::state::video::OamEntry;
    use data::spritemap::{SpriteAttributes, SpritemapEntry};
    use render::budget::SlotsUsed;
    let look = |tile, palette, priority| SpriteAttributes {
        tile,
        palette,
        priority,
        ..SpriteAttributes::default()
    };
    let picture = Spritemap {
        entries: vec![
            SpritemapEntry {
                x: -4,
                y: 0xfc,
                size: SpriteSize::Large,
                attributes: look(0x23, 5, 2),
            },
            SpritemapEntry {
                x: 4,
                y: 4,
                size: SpriteSize::Small,
                attributes: look(0x45, 5, 2),
            },
        ],
    };
    let mut batch = NmiBatch {
        sprites: SlotsUsed(1),
        ..NmiBatch::default()
    };
    batch
        .draw_sprites(
            Placing::Wrapping,
            &burst_picture(&picture, Pair { x: 0, y: -2 }),
        )
        .unwrap();
    batch
        .draw_sprites(
            Placing::Wrapping,
            &burst_picture(&picture, Pair { x: 0, y: 254 }),
        )
        .unwrap();
    let compact = |entry: &OamEntry| (entry.x, entry.y, entry.tile);
    assert_eq!(
        batch.oam.low[1..5].iter().map(compact).collect::<Vec<_>>(),
        [
            (252, HIDDEN_Y, 0x23),
            (4, 2, 0x45),
            (252, 250, 0x23),
            (4, HIDDEN_Y, 0x45)
        ]
    );
    assert_eq!(batch.sprites, SlotsUsed(5));
    assert_eq!(batch.oam.high[0], 0b1100_1100);
}
