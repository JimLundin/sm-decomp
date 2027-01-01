use super::{
    Burst, BurstKind, ContentFingerprint, Fault, Frames, Pair, ShaftEffects, Spritemap,
    burst_picture,
};
use crate::exact::sprites::HIDDEN_Y;
use crate::production::played::station::ActorFault;
use crate::state::video::NmiBatch;
use data::spritemap::SpriteSize;

fn pool(burst: Burst, waiting: types::program::Cursor) -> actors::effect::EffectPlaces {
    use actors::effect::ActiveEffect;
    core::array::from_fn(|index| match index {
        17 => Some(ActiveEffect {
            burst,
            cursor: types::program::clip::START,
        }),
        2 => Some(ActiveEffect {
            burst,
            cursor: waiting,
        }),
        _ => None,
    })
}

#[test]
fn the_pool_codec_retains_waiting_and_showing_slots_and_rejects_stale_frames() {
    use actors::shaft::picture::RoomPoint;
    use types::program::{At, Cursor, StepIndex, clip};

    let art = crate::production::played::tests::plain_burst_art();
    let burst = Burst {
        kind: BurstKind::Smoke,
        centre: RoomPoint { x: 20, y: 30 },
    };
    let waiting = Cursor {
        at: At::On(StepIndex(3)),
        ..clip::START
    };
    let saved = ShaftEffects {
        slots: pool(burst, waiting).into(),
        art: Some(art.fingerprint),
    };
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

    for cursor in stale_cursors() {
        let stale = ShaftEffects {
            slots: pool(burst, cursor).into(),
            art: saved.art,
        };
        assert_eq!(
            stale.validate(Some(&art)),
            Err(Fault::Actor(ActorFault::SHAFT_EFFECT_CONTENT))
        );
    }
}

fn stale_cursors() -> [types::program::Cursor; 5] {
    use types::program::{At, Cursor, StepIndex, Times, clip};

    let too_long = Frames::new(2).unwrap();
    [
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
    ]
}

fn two_piece_picture() -> Spritemap {
    use data::spritemap::{SpriteAttributes, SpritemapEntry};
    let look = |tile, palette, priority| SpriteAttributes {
        tile,
        palette,
        priority,
        ..SpriteAttributes::default()
    };
    Spritemap {
        entries: Vec::from([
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
        ]),
    }
}

#[test]
fn room_effects_hide_vertical_overruns_without_reordering_pieces() {
    use render::budget::SlotsUsed;
    let picture = two_piece_picture();
    let mut batch = NmiBatch::default();
    batch.reserve_sprites(SlotsUsed(1));
    let first = burst_picture(&picture, Pair { x: 0, y: -2 }).unwrap();
    assert_eq!(first.layer, render::sprite::SpriteLayer::ActorShotsAhead);
    batch
        .append_sprite_request(&data::assets::actors::BASE_COLOURS, &first)
        .unwrap();
    batch
        .append_sprite_request(
            &data::assets::actors::BASE_COLOURS,
            &burst_picture(&picture, Pair { x: 0, y: 254 }).unwrap(),
        )
        .unwrap();
    assert_eq!(
        batch
            .oam
            .low
            .iter()
            .skip(1)
            .take(4)
            .copied()
            .map(placed)
            .collect::<Vec<_>>(),
        [
            Placed::at(252, HIDDEN_Y, 0x23),
            Placed::at(4, 2, 0x45),
            Placed::at(252, 250, 0x23),
            Placed::at(4, HIDDEN_Y, 0x45)
        ]
    );
    assert_eq!(batch.sprites.used, SlotsUsed(5));
    assert_eq!(batch.oam.high.first(), Some(&0b1100_1100));
}

#[derive(Debug, PartialEq, Eq)]
struct Placed {
    x: u8,
    y: u8,
    tile: u8,
}

impl Placed {
    const fn at(x: u8, y: u8, tile: u8) -> Self {
        Self { x, y, tile }
    }
}

const fn placed(entry: crate::state::video::OamEntry) -> Placed {
    Placed::at(entry.x, entry.y, entry.tile)
}

fn arrive(shaft: &mut super::EscapeShaft, art: &super::BurstArt, x: u16, left: u16) {
    use core::num::Wrapping;
    let arrival = super::RumbleBurst {
        particle: super::RumbleParticle::Smoke,
        centre: Pair {
            x: Wrapping(x),
            y: Wrapping(20),
        },
        sound: sound::EffectOffer::usual(sound::CueId::ShaftExplosion),
    };
    let view = Pair {
        x: Wrapping(left),
        y: Wrapping(0),
    };
    shaft
        .advance_effects(Some(arrival), view, Some(art))
        .unwrap();
}

#[test]
fn scrolling_one_burst_offscreen_leaves_its_slot_for_replacement_through_restore() {
    use super::EscapeShaft;
    use crate::production::shaft_entry::View;
    let art = crate::production::played::tests::plain_burst_art();
    let mut direct = EscapeShaft::place(&View::default()).unwrap();
    arrive(&mut direct, &art, 30, 0);
    arrive(&mut direct, &art, 5, 0);
    assert_eq!(
        burst_positions(&direct.effects),
        [position(16, 5), position(17, 30)]
    );
    arrive(&mut direct, &art, 50, 10);
    assert_eq!(
        burst_positions(&direct.effects),
        [position(15, 50), position(17, 30)]
    );
    let saved = canonical::try_to_bytes(&direct.effects).unwrap();
    let mut restored = EscapeShaft::place(&View::default()).unwrap();
    restored.restore_effects(&saved, Some(&art)).unwrap();
    assert_eq!(restored, direct);
    for resumed in [&mut restored, &mut direct] {
        arrive(resumed, &art, 70, 10);
        assert_eq!(
            burst_positions(&resumed.effects),
            [position(15, 50), position(16, 70), position(17, 30)]
        );
    }
    assert_eq!(restored, direct);
    assert_eq!(
        canonical::try_to_bytes(&restored.effects).unwrap(),
        canonical::try_to_bytes(&direct.effects).unwrap()
    );
}

fn burst_positions(active: &ShaftEffects) -> Vec<BurstPosition> {
    active
        .slots()
        .places()
        .iter()
        .enumerate()
        .filter_map(|(slot, occupant)| Some(position(slot, occupant.as_ref()?.burst.centre.x)))
        .collect()
}

#[derive(Debug, PartialEq, Eq)]
struct BurstPosition {
    slot: usize,
    x: u16,
}

const fn position(slot: usize, x: u16) -> BurstPosition {
    BurstPosition { slot, x }
}
