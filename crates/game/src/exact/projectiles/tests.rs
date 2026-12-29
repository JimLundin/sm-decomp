use types::{Pair, weapons::FiringDirection};

fn shot() -> ::projectiles::ShotBody {
    ::projectiles::ShotBody {
        kind: ::projectiles::ShotKind::Beam,
        position: Pair {
            x: ::projectiles::FixedPosition(12),
            y: ::projectiles::FixedPosition(23),
        },
        heading: FiringDirection::DownLeft,
        speed: Pair {
            x: ::projectiles::BeamSpeed(-6),
            y: ::projectiles::BeamSpeed(6),
        },
        radius: Pair {
            x: ::projectiles::Radius(4),
            y: ::projectiles::Radius(5),
        },
        damage: ::projectiles::Damage::new(13).unwrap(),
        trail: ::projectiles::WrappingTimer(u16::MAX),
        clip: ::projectiles::ClipId::PowerBeam(::projectiles::PowerClipId::Flight(
            FiringDirection::DownLeft,
        )),
        next_frame: ::projectiles::ClipFrame::new(2, 2).unwrap(),
        remaining_hold: ::projectiles::WrappingTimer(0),
        picture: Some(::projectiles::PictureId(u16::MAX)),
        trail_appearance: Some(::projectiles::TrailAppearanceId::PowerBeam(
            ::projectiles::PowerTrailId(u16::MAX),
        )),
    }
}

fn checkpoint_shot_slot(slot: ::projectiles::ShotSlot) -> ::projectiles::ShotState {
    use ::projectiles::ShotSlot::{Slot0, Slot1, Slot2, Slot3, Slot4};

    match slot {
        Slot0 => ::projectiles::ShotState::Flying {
            body: shot(),
            consumed: ::projectiles::ShotConsumption::Available,
        },
        Slot1 | Slot2 | Slot3 | Slot4 => ::projectiles::ShotState::Free {
            trail: ::projectiles::WrappingTimer(0),
            retained_fraction: Pair {
                x: ::projectiles::PixelFraction(0),
                y: ::projectiles::PixelFraction(0),
            },
        },
    }
}

fn checkpoint_exhaust_position(index: usize) -> ::projectiles::ExhaustSlot {
    match index {
        0 => ::projectiles::ExhaustSlot::Puff(::projectiles::ExhaustPuff {
            position: Pair { x: 7, y: 8 },
            appearance: ::projectiles::TrailAppearanceId::CinematicMissileExhaust,
            picture: Some(::projectiles::PictureId(0)),
            next_frame: ::projectiles::ClipFrame::new(1, 2).unwrap(),
            remaining_hold: ::projectiles::WrappingTimer(3),
        }),
        _ => ::projectiles::ExhaustSlot::Free,
    }
}

#[test]
fn world_checkpoint_restores_occupied_shot_and_exhaust_slots() {
    let state = ::projectiles::State {
        cooldown: ::projectiles::ShotCooldown(0),
        count: ::projectiles::ShotCount(1),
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
