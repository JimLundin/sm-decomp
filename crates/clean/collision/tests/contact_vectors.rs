use collision::{
    ContactConditions, ContactEdges, ContactShot, DoorContact, ProtectionFrames, ShotCount,
    consumption, edges_touch, overlaps_door, radii_overlap, wrapped_radii_overlap,
};
use serde::Deserialize;
use std::num::Wrapping;
use types::{Hitbox, Pair};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Suite {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    entries: Vec<Entry>,
    source: Source,
    count: u16,
    door: Door,
    shots: [Shot; 5],
    conditions: Conditions,
    after: After,
    repeat: Option<u16>,
    frame: Option<u16>,
    actor: Option<u16>,
    observation: Option<String>,
}

impl Vector {
    fn run(&self) -> &[Entry] {
        run_vector(self);
        &self.entries
    }
}

#[derive(Deserialize)]
enum Entry {
    ContactAllowed,
    BoxOverlap,
    FirstPowerShot,
}

#[derive(Deserialize)]
enum Source {
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    slot: i16,
}

#[derive(Deserialize)]
enum DoorKind {
    Passable,
    WithoutFigure,
    Box,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Door {
    kind: DoorKind,
    centre: [u16; 2],
    radius: [u16; 2],
}

impl Door {
    const fn contact(&self) -> DoorContact {
        match self.kind {
            DoorKind::Passable => DoorContact::Passable,
            DoorKind::WithoutFigure => DoorContact::WithoutFigure,
            DoorKind::Box => DoorContact::Box(figure(self.centre, self.radius)),
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "kind", deny_unknown_fields)]
enum Shot {
    Free {},
    Impact {},
    Power {
        centre: [u16; 2],
        radius: [u16; 2],
        consumed: bool,
    },
}

impl Shot {
    const fn contact(self) -> ContactShot {
        match self {
            Self::Free {} => ContactShot::Free,
            Self::Impact {} => ContactShot::Impact,
            Self::Power {
                centre,
                radius,
                consumed,
            } => ContactShot::Power {
                figure: figure(centre, radius),
                consumed,
            },
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "Vector mirrors five independent facts"
)]
struct Conditions {
    actor_updates: bool,
    interactions: bool,
    #[serde(rename = "Samus_stopped")]
    samus_stopped: bool,
    enemies_stopped: bool,
    processing_member: bool,
    protection: u16,
}

impl Conditions {
    const fn facts(&self) -> ContactConditions {
        ContactConditions {
            actor_updates_enabled: self.actor_updates,
            interactions_enabled: self.interactions,
            samus_time_stopped: self.samus_stopped,
            enemies_stopped_in_time: self.enemies_stopped,
            processing_membership: self.processing_member,
            protection_remaining: ProtectionFrames(self.protection),
        }
    }
}

const fn figure(centre: [u16; 2], radius: [u16; 2]) -> Hitbox {
    let [x, y] = centre;
    let [rx, ry] = radius;
    Hitbox {
        centre: Pair {
            x: Wrapping(x),
            y: Wrapping(y),
        },
        radius: Pair {
            x: Wrapping(rx),
            y: Wrapping(ry),
        },
    }
}

fn run_vector(vector: &Vector) {
    let mut shots = vector.shots.map(Shot::contact);
    let door = vector.door.contact();
    let facts = vector.conditions.facts();
    for _ in 0..vector.repeat.unwrap_or(1) {
        let before = shots;
        let slot = consumption(facts, door, ShotCount(vector.count), (0_i16..).zip(shots));
        assert_eq!(
            slot.unwrap_or(-1),
            vector.after.slot,
            "{} consumption",
            vector.id
        );
        assert_eq!(shots, before, "{} must not mutate bodies", vector.id);
        let returned = (0_i16..)
            .zip(&mut shots)
            .find(|(number, _)| Some(*number) == slot);
        let Some((_, body)) = returned else {
            continue;
        };
        assert!(
            matches!(body, ContactShot::Power { .. }),
            "returned slot must hold Power"
        );
        if let ContactShot::Power { consumed, .. } = body {
            *consumed = true;
        }
    }
    assert!(matches!(vector.source, Source::Constructed));
    if let Some(observation) = &vector.observation {
        assert_eq!(observation, "translated geometry");
        assert!(vector.frame.is_some());
        assert!(vector.actor.is_some());
    }
}

#[test]
fn every_vector_runs() -> Result<(), Box<dyn std::error::Error>> {
    let suite: Suite = toml::from_str(&vector_file::read("contact")?)?;
    assert_eq!(suite.vector.len(), 30);
    for vector in &suite.vector {
        vector.run();
    }
    Ok(())
}

#[test]
fn full_word_domains_and_wrapped_large_radii() {
    let door = figure([0, 0], [u16::MAX, u16::MAX]);
    let shot = figure([0x8000, 0x8000], [u16::MAX, u16::MAX]);
    assert!(overlaps_door(shot, door));
    let facts = ContactConditions {
        actor_updates_enabled: true,
        interactions_enabled: true,
        samus_time_stopped: false,
        enemies_stopped_in_time: false,
        processing_membership: true,
        protection_remaining: ProtectionFrames(0),
    };
    assert_eq!(
        facts.allowed_box(DoorContact::Box(door), ShotCount(u16::MAX)),
        Some(door)
    );
    assert_eq!(
        ContactConditions {
            protection_remaining: ProtectionFrames(u16::MAX),
            ..facts
        }
        .allowed_box(DoorContact::Box(door), ShotCount(u16::MAX)),
        None
    );
    assert!(overlaps_door(
        figure([0x8000, 0x8000], [0x8001, 0x8001]),
        figure([0, 0], [0, 0])
    ));
    assert!(!overlaps_door(
        figure([0, 0], [0, 0]),
        figure([0, 0], [0, 0])
    ));
}

#[test]
fn radius_rules_keep_their_distinct_boundaries() {
    let distances = [0_u16, 1, 2, 0x7fff, 0x8000, 0x8001, u16::MAX];
    let radii = [0_u16, 1, 2, 0x7fff, 0x8000, 0x8001, u16::MAX];
    for delta in distances {
        let gap = delta.cast_signed().unsigned_abs();
        let pairs = radii.into_iter().flat_map(|a| radii.map(|b| (a, b)));
        for (a, b) in pairs {
            let body = figure([delta, delta], [a, a]);
            let other = figure([0, 0], [b, b]);
            let door_rule = gap < a || gap.wrapping_sub(a) < b;
            let tail_rule = u32::from(gap) < u32::from(a) + u32::from(b);
            let movement_rule = gap < a.wrapping_add(b);
            assert_eq!(radii_overlap(body, other), door_rule);
            assert_eq!(radii_overlap(body, other), tail_rule);
            assert_eq!(wrapped_radii_overlap(body, other), movement_rule);
        }
    }
}

#[test]
fn puff_edges_keep_their_contact_boundaries_across_zero() {
    let body = figure([0, 0], [4, 4]);
    let reaches_left = ContactEdges {
        left: Wrapping(0xfffb),
        right: Wrapping(0xfffc),
        top: Wrapping(0),
        bottom: Wrapping(1),
    };
    assert!(edges_touch(reaches_left, body));
    assert!(!edges_touch(
        ContactEdges {
            right: Wrapping(0xfffb),
            ..reaches_left
        },
        body
    ));
    assert!(!edges_touch(
        ContactEdges {
            left: Wrapping(4),
            right: Wrapping(5),
            ..reaches_left
        },
        body
    ));
}

#[test]
fn vector_schema_rejects_unknown_keys_and_capabilities() {
    assert!(toml::from_str::<Suite>("vector = []\nunknown = true").is_err());
    assert!(toml::from_str::<Shot>("kind = 'Missile'").is_err());
    assert!(toml::from_str::<Shot>("kind = 'Free'\nconsumed = false").is_err());
}
