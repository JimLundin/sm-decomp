use super::*;

#[test]
fn the_pool_codec_retains_waiting_and_showing_slots_and_rejects_stale_frames() {
    use core::num::NonZeroU16;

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
    saved.slots.0.0[17] = Some(ActiveEffect {
        burst,
        phase: EffectPhase::Waiting,
    });
    saved.slots.0.0[2] = Some(ActiveEffect {
        burst,
        phase: EffectPhase::Showing {
            frame: 3,
            remaining: NonZeroU16::MIN,
        },
    });
    let restored: ShaftEffects = canonical::from_bytes(&canonical::to_bytes(&saved)).unwrap();
    assert_eq!(restored, saved);
    assert_eq!(restored.validate(Some(&art)), Ok(()));

    for (frame, remaining) in [(4, 1), (3, 2)] {
        saved.slots.0.0[2] = Some(ActiveEffect {
            burst,
            phase: EffectPhase::Showing {
                frame,
                remaining: NonZeroU16::new(remaining).unwrap(),
            },
        });
        assert_eq!(saved.validate(Some(&art)), Err(Fault::ShaftEffectContent));
    }
}

#[test]
fn slot_state_has_the_pinned_canonical_shape() {
    assert_eq!(canonical::model::pin_holds::<EffectPoolPin>(), Ok(()));
}
