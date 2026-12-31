use super::{
    Burst, BurstKind, ContentFingerprint, Fault, Frames, NmiBatch, Pair, Placing, ShaftEffects,
    Spritemap, burst_picture,
};
use crate::exact::sprites::HIDDEN_Y;
use crate::production::played::station::ActorFault;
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
    assert_eq!(batch.sprites, SlotsUsed(5));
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

fn smoke(x: u16) -> Burst {
    Burst {
        kind: BurstKind::Smoke,
        centre: actors::shaft::picture::RoomPoint { x, y: 20 },
    }
}

#[test]
fn an_expired_burst_leaves_its_slot_for_the_next_arrival_through_restore() {
    use actors::shaft::picture::{PreScrollView, RoomPoint};
    let art = crate::production::played::tests::plain_burst_art();
    let mut slots = super::EffectSlots::default();
    slots.accept(&[smoke(30), smoke(300), smoke(50)]);
    let view = PreScrollView(RoomPoint { x: 0, y: 0 });
    slots.advance(view, &art.clips);
    let active = ShaftEffects {
        slots,
        art: Some(art.fingerprint),
    };
    assert_eq!(
        burst_positions(&active),
        [position(15, 50), position(17, 30)]
    );
    let saved = canonical::try_to_bytes(&active).unwrap();
    let mut restored: ShaftEffects = canonical::from_bytes(&saved).unwrap();
    assert_eq!(restored, active);
    assert_eq!(restored.validate(Some(&art)), Ok(()));
    let mut direct = active;
    let filled = [position(15, 50), position(16, 70), position(17, 30)];
    for resumed in [&mut restored, &mut direct] {
        resumed.slots.accept(&[smoke(70)]);
        assert_eq!(burst_positions(resumed), filled);
        resumed.slots.advance(view, &art.clips);
    }
    assert_eq!(restored, direct);
    assert_eq!(burst_positions(&direct), filled);
    assert_eq!(direct.validate(Some(&art)), Ok(()));
    assert_eq!(
        canonical::try_to_bytes(&restored).unwrap(),
        canonical::try_to_bytes(&direct).unwrap()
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
