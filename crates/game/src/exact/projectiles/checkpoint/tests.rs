use super::{
    Deserialize, FiringDirection, Pair, SavedBody, Serialize, archived_clip_name, clip_id,
    projectiles,
};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Body(#[serde(with = "SavedBody")] projectiles::ShotBody);

fn shot() -> projectiles::ShotBody {
    projectiles::ShotBody {
        kind: projectiles::ShotKind::Beam,
        position: Pair {
            x: projectiles::FixedPosition(12),
            y: projectiles::FixedPosition(23),
        },
        heading: FiringDirection::DownLeft,
        speed: Pair {
            x: projectiles::BeamSpeed(-6),
            y: projectiles::BeamSpeed(6),
        },
        radius: Pair {
            x: projectiles::Radius(4),
            y: projectiles::Radius(5),
        },
        damage: projectiles::Damage::new(13).unwrap(),
        trail: projectiles::WrappingTimer(u16::MAX),
        clip: projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Flight(
            FiringDirection::DownLeft,
        )),
        next_frame: projectiles::ClipFrame::new(2, 2).unwrap(),
        remaining_hold: projectiles::WrappingTimer(0),
        picture: Some(projectiles::PictureId(u16::MAX)),
        trail_appearance: Some(projectiles::TrailAppearanceId::PowerBeam(
            projectiles::PowerTrailId(u16::MAX),
        )),
    }
}

struct ArchivedIdentifiers<'a> {
    clip: &'a str,
    picture: Option<&'a str>,
    trail_appearance: Option<&'a str>,
}

fn archived(
    body: &projectiles::ShotBody,
    identifiers: &ArchivedIdentifiers<'_>,
) -> canonical::CheckpointBytes {
    canonical::try_to_bytes(&(
        body.kind,
        body.position,
        body.heading,
        body.speed,
        body.radius,
        body.damage,
        body.trail,
        identifiers.clip,
        body.next_frame,
        body.remaining_hold,
        identifiers.picture,
        identifiers.trail_appearance,
    ))
    .unwrap()
}

#[test]
fn prior_projectile_identifiers_keep_the_same_checkpoint_bytes() {
    let body = shot();
    let bytes = archived(
        &body,
        &ArchivedIdentifiers {
            clip: "Flight(DownLeft)",
            picture: Some("65535"),
            trail_appearance: Some("65535"),
        },
    );
    assert_eq!(canonical::from_bytes::<Body>(&bytes).unwrap().0, body);
    assert_eq!(canonical::try_to_bytes(&Body(body)).unwrap(), bytes);
}

#[test]
fn checkpoint_refuses_unknown_projectile_identifiers() {
    let body = shot();
    for ids in [
        ArchivedIdentifiers {
            clip: "Flight(Unknown)",
            picture: None,
            trail_appearance: None,
        },
        ArchivedIdentifiers {
            clip: "Flight(DownLeft)",
            picture: Some("65536"),
            trail_appearance: None,
        },
        ArchivedIdentifiers {
            clip: "Flight(DownLeft)",
            picture: None,
            trail_appearance: Some("65536"),
        },
        ArchivedIdentifiers {
            clip: "Flight(DownLeft)",
            picture: None,
            trail_appearance: Some("unknown-exhaust"),
        },
    ] {
        assert_eq!(
            canonical::from_bytes::<Body>(&archived(&body, &ids)).ok(),
            None
        );
    }
}

fn checkpoint_shot_slot(slot: projectiles::ShotSlot) -> projectiles::ShotState {
    use projectiles::ShotSlot::{Slot0, Slot1, Slot2, Slot3, Slot4};

    match slot {
        Slot0 => projectiles::ShotState::Flying {
            body: shot(),
            consumed: projectiles::ShotConsumption::Available,
        },
        Slot1 | Slot2 | Slot3 | Slot4 => projectiles::ShotState::Free {
            trail: projectiles::WrappingTimer(0),
            retained_fraction: Pair {
                x: projectiles::PixelFraction(0),
                y: projectiles::PixelFraction(0),
            },
        },
    }
}

fn checkpoint_exhaust_position(index: usize) -> projectiles::ExhaustSlot {
    match index {
        0 => projectiles::ExhaustSlot::Puff(projectiles::ExhaustPuff {
            position: Pair { x: 7, y: 8 },
            appearance: projectiles::TrailAppearanceId::CinematicMissileExhaust,
            picture: Some(projectiles::PictureId(0)),
            next_frame: projectiles::ClipFrame::new(1, 2).unwrap(),
            remaining_hold: projectiles::WrappingTimer(3),
        }),
        _ => projectiles::ExhaustSlot::Free,
    }
}

#[test]
fn world_checkpoint_restores_occupied_shot_and_exhaust_slots() {
    let state = projectiles::State {
        cooldown: projectiles::ShotCooldown(0),
        count: projectiles::ShotCount(1),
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

#[test]
fn archived_names_round_trip_every_projectile_clip() {
    for clip in data::assets::projectile::FLIGHT_HEADINGS
        .into_iter()
        .map(|heading| projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Flight(heading)))
        .chain([
            projectiles::ClipId::PowerBeam(projectiles::PowerClipId::Impact),
            projectiles::ClipId::CinematicMissileFlight,
            projectiles::ClipId::CinematicMissileImpact,
        ])
    {
        assert_eq!(clip_id(archived_clip_name(clip)), Some(clip));
    }
}
