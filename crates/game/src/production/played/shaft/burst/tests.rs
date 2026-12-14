use super::*;

#[test]
fn the_pool_codec_retains_waiting_and_showing_slots_and_rejects_stale_frames() {
    use actors::{
        ceres::picture::RoomPoint,
        effect::{ActiveEffect, WAITING},
    };
    use core::num::NonZeroU16;
    use types::program::{At, Cursor, StepIndex, Times};

    let picture = || Picture {
        hold: NonZeroU16::MIN,
        sprites: data::spritemap::Spritemap::default(),
    };
    let art = BurstArt::new(ShaftBurst {
        smoke: core::array::from_fn(|_| picture()),
        small_explosion: core::array::from_fn(|_| picture()),
    });
    let burst = Burst {
        kind: BurstKind::Smoke,
        centre: RoomPoint { x: 20, y: 30 },
    };
    let mut saved = ShaftEffects {
        art: Some(art.fingerprint),
        ..ShaftEffects::default()
    };
    saved.slots.0[17] = Some(ActiveEffect {
        burst,
        cursor: WAITING,
    });
    saved.slots.0[2] = Some(ActiveEffect {
        burst,
        cursor: Cursor {
            at: At::On(StepIndex(3)),
            ..WAITING
        },
    });
    let restored: ShaftEffects = canonical::from_bytes(&canonical::to_bytes(&saved)).unwrap();
    assert_eq!(restored, saved);
    assert_eq!(restored.validate(Some(&art)), Ok(()));

    let too_long = Frames::new(2).unwrap();
    for cursor in [
        Cursor {
            at: At::On(StepIndex(4)),
            ..WAITING
        },
        Cursor {
            at: At::On(StepIndex(3)),
            hold: too_long,
            counter: None,
        },
        Cursor {
            at: At::Before(StepIndex(1)),
            ..WAITING
        },
        Cursor {
            hold: too_long,
            ..WAITING
        },
        Cursor {
            counter: Times::new(1),
            ..WAITING
        },
    ] {
        saved.slots.0[2] = Some(ActiveEffect { burst, cursor });
        assert_eq!(saved.validate(Some(&art)), Err(Fault::ShaftEffectContent));
    }
}
