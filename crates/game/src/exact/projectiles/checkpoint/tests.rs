use super::{
    Deserialize, FiringDirection, Pair, SavedBody, Serialize, archived_clip_name, beam, clip_id,
};

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Body(#[serde(with = "SavedBody")] beam::ShotBody);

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

struct ArchivedIdentifiers {
    clip: String,
    picture: Option<String>,
    trail_appearance: Option<String>,
}

fn archived(
    body: &beam::ShotBody,
    identifiers: &ArchivedIdentifiers,
) -> canonical::CheckpointBytes {
    canonical::try_to_bytes(&(
        body.kind,
        body.position,
        body.heading,
        body.speed,
        body.radius,
        body.damage,
        body.trail,
        &identifiers.clip,
        body.next_frame,
        body.remaining_hold,
        &identifiers.picture,
        &identifiers.trail_appearance,
    ))
    .unwrap()
}

#[test]
fn prior_projectile_identifiers_keep_the_same_checkpoint_bytes() {
    let body = shot();
    let bytes = archived(
        &body,
        &ArchivedIdentifiers {
            clip: String::from("Flight(DownLeft)"),
            picture: Some(String::from("65535")),
            trail_appearance: Some(String::from("65535")),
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
            clip: String::from("Flight(Unknown)"),
            picture: None,
            trail_appearance: None,
        },
        ArchivedIdentifiers {
            clip: String::from("Flight(DownLeft)"),
            picture: Some(String::from("65536")),
            trail_appearance: None,
        },
        ArchivedIdentifiers {
            clip: String::from("Flight(DownLeft)"),
            picture: None,
            trail_appearance: Some(String::from("65536")),
        },
        ArchivedIdentifiers {
            clip: String::from("Flight(DownLeft)"),
            picture: None,
            trail_appearance: Some(String::from("unknown-exhaust")),
        },
    ] {
        assert_eq!(
            canonical::from_bytes::<Body>(&archived(&body, &ids)).ok(),
            None
        );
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
    assert_eq!(restored.as_ref(), &world);
}

#[test]
fn archived_names_round_trip_every_projectile_clip() {
    for clip in data::assets::projectile::FLIGHT_HEADINGS
        .into_iter()
        .map(|heading| beam::ClipId::PowerBeam(beam::PowerClipId::Flight(heading)))
        .chain([
            beam::ClipId::PowerBeam(beam::PowerClipId::Impact),
            beam::ClipId::CinematicMissileFlight,
            beam::ClipId::CinematicMissileImpact,
        ])
    {
        assert_eq!(clip_id(archived_clip_name(clip)), Some(clip));
    }
}
