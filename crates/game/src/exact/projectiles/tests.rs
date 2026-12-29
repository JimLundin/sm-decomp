use ::projectiles as beam;
use types::{Pair, weapons::FiringDirection};

fn shot() -> beam::ShotBody {
    beam::ShotBody {
        kind: beam::ShotKind::Beam,
        position: Pair {
            x: beam::FixedPosition(12),
            y: beam::FixedPosition(23),
        },
        heading: FiringDirection::DownLeft,
        speed: Pair {
            x: beam::BeamSpeed(-6),
            y: beam::BeamSpeed(6),
        },
        radius: Pair {
            x: beam::Radius(4),
            y: beam::Radius(5),
        },
        damage: beam::Damage::new(13).unwrap(),
        trail: beam::WrappingTimer(u16::MAX),
        clip: beam::ClipId::PowerBeam(beam::PowerClipId::Flight(FiringDirection::DownLeft)),
        next_frame: beam::ClipFrame::new(2, 2).unwrap(),
        remaining_hold: beam::WrappingTimer(0),
        picture: Some(beam::PictureId(u16::MAX)),
        trail_appearance: Some(beam::TrailAppearanceId::PowerBeam(beam::PowerTrailId(
            u16::MAX,
        ))),
    }
}

fn checkpoint_shot_slot(slot: beam::ShotSlot) -> beam::ShotState {
    use beam::ShotSlot::{Slot0, Slot1, Slot2, Slot3, Slot4};

    match slot {
        Slot0 => beam::ShotState::Flying {
            body: shot(),
            consumed: beam::ShotConsumption::Available,
        },
        Slot1 | Slot2 | Slot3 | Slot4 => beam::ShotState::Free {
            trail: beam::WrappingTimer(0),
            retained_fraction: Pair {
                x: beam::PixelFraction(0),
                y: beam::PixelFraction(0),
            },
        },
    }
}

fn checkpoint_exhaust_position(index: usize) -> beam::ExhaustSlot {
    match index {
        0 => beam::ExhaustSlot::Puff(beam::ExhaustPuff {
            position: Pair { x: 7, y: 8 },
            appearance: beam::TrailAppearanceId::CinematicMissileExhaust,
            picture: Some(beam::PictureId(0)),
            next_frame: beam::ClipFrame::new(1, 2).unwrap(),
            remaining_hold: beam::WrappingTimer(3),
        }),
        _ => beam::ExhaustSlot::Free,
    }
}

#[test]
fn world_checkpoint_restores_occupied_shot_and_exhaust_slots() {
    let state = beam::State {
        cooldown: beam::ShotCooldown(0),
        count: beam::ShotCount(1),
        slots: enum_map::EnumMap::from_fn(checkpoint_shot_slot),
        exhaust: core::array::from_fn(checkpoint_exhaust_position),
    };
    let world = crate::State {
        projectiles: Some(Box::new(state)),
        ..crate::State::default()
    };
    let bytes = crate::exact::checkpoint::save_world(&world).unwrap();
    let restored = crate::exact::checkpoint::restore_seed(
        &crate::production::ProductionContent::default(),
        &bytes,
        crate::production::Selection::default(),
    )
    .unwrap();
    assert_eq!(*restored, world);
}
