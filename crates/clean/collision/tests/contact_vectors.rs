use collision::{
    ActorUpdates, ContactConditions, ContactEdges, ContactShot, ContactTime, DoorContact,
    DoorMeeting, Interactions, ProcessingMembership, ProtectionFrames, ShotConsumption, ShotCount,
    door_meeting, has_edge_contact, has_radii_overlap, is_wrapped_overlap,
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
    repeat: Option<std::num::NonZeroUsize>,
    door: Door,
    shots: [Shot; 5],
    conditions: Conditions,
    after: After,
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

#[derive(Debug, PartialEq, Deserialize)]
enum Source {
    #[serde(rename = "constructed")]
    Constructed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum After {
    Unconsumed,
    Consumed(usize),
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
    Free(vector_file::EmptyTable),
    Impact(vector_file::EmptyTable),
    Power {
        centre: [u16; 2],
        radius: [u16; 2],
        consumed: ShotConsumption,
    },
}

impl Shot {
    const fn contact(self) -> ContactShot {
        match self {
            Self::Free(_) => ContactShot::Free,
            Self::Impact(_) => ContactShot::Impact,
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
struct Conditions {
    actor_updates: ActorUpdates,
    interactions: Interactions,
    samus_time: ContactTime,
    enemies_time: ContactTime,
    processing_membership: ProcessingMembership,
    protection: u16,
}

impl Conditions {
    const fn facts(&self) -> ContactConditions {
        ContactConditions {
            actor_updates: self.actor_updates,
            interactions: self.interactions,
            samus_time: self.samus_time,
            enemies_time: self.enemies_time,
            processing_membership: self.processing_membership,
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

const fn consumed(shot: ContactShot) -> ContactShot {
    match shot {
        ContactShot::Power { figure, .. } => ContactShot::Power {
            figure,
            consumed: ShotConsumption::Consumed,
        },
        ContactShot::Free | ContactShot::Impact => shot,
    }
}

fn consume(shots: Vec<ContactShot>, index: usize) -> Vec<ContactShot> {
    shots
        .into_iter()
        .enumerate()
        .map(|(slot, shot)| if slot == index { consumed(shot) } else { shot })
        .collect()
}

fn consumed_index(
    facts: ContactConditions,
    door: DoorContact,
    count: ShotCount,
    shots: &[ContactShot],
) -> Option<usize> {
    let door_box = facts.allowed_box(door, count)?;
    shots
        .iter()
        .position(|&shot| door_meeting(shot, door_box) == DoorMeeting::Consumed)
}

fn contact_once(vector: &Vector, shots: Vec<ContactShot>) -> Vec<ContactShot> {
    let door = vector.door.contact();
    let facts = vector.conditions.facts();
    let count = ShotCount(vector.count);
    let after = match consumed_index(facts, door, count, &shots) {
        None => After::Unconsumed,
        Some(index) => After::Consumed(index),
    };
    assert_eq!(after, vector.after, "{} consumption", vector.id);
    match after {
        After::Unconsumed => shots,
        After::Consumed(index) => consume(shots, index),
    }
}

fn run_vector(vector: &Vector) {
    let contacts = vector.shots.map(Shot::contact).to_vec();
    let repeats = vector.repeat.unwrap_or(std::num::NonZeroUsize::MIN).get();
    let _ = (0..repeats).fold(contacts, |shots, _| contact_once(vector, shots));
    assert_eq!(vector.source, Source::Constructed);
    if let Some(observation) = &vector.observation {
        assert_eq!(observation, "translated geometry");
        assert_ne!(vector.frame, None, "vector.frame must not be None");
        assert_ne!(vector.actor, None, "vector.actor must not be None");
    }
}

#[test]
fn every_vector_runs() {
    let text = vector_file::read("contact").expect("the contact vectors read");
    let suite: Suite = toml::from_str(&text).expect("the contact vectors parse");
    assert_eq!(suite.vector.len(), 30);
    for vector in &suite.vector {
        let _ = vector.run();
    }
}

#[test]
fn full_word_domains_and_wrapped_large_radii() {
    let door = figure([0, 0], [u16::MAX, u16::MAX]);
    let shot = figure([0x8000, 0x8000], [u16::MAX, u16::MAX]);
    let facts = open_conditions();
    assert_eq!(door_consumer(shot, door), Some(0));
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
    assert_eq!(
        door_consumer(
            figure([0x8000, 0x8000], [0x8001, 0x8001]),
            figure([0, 0], [0, 0])
        ),
        Some(0)
    );
    assert_eq!(
        door_consumer(figure([0, 0], [0, 0]), figure([0, 0], [0, 0])),
        None
    );
}

const fn open_conditions() -> ContactConditions {
    ContactConditions {
        actor_updates: ActorUpdates::Enabled,
        interactions: Interactions::Enabled,
        samus_time: ContactTime::Running,
        enemies_time: ContactTime::Running,
        processing_membership: ProcessingMembership::Present,
        protection_remaining: ProtectionFrames(0),
    }
}

fn door_consumer(shot: Hitbox, door: Hitbox) -> Option<usize> {
    let power = ContactShot::Power {
        figure: shot,
        consumed: ShotConsumption::Available,
    };
    consumed_index(
        open_conditions(),
        DoorContact::Box(door),
        ShotCount(1),
        &[power],
    )
}

#[test]
fn radius_rules_keep_their_distinct_boundaries() {
    let distances = [0_u16, 1, 2, 0x7fff, 0x8000, 0x8001, u16::MAX];
    let radii = [0_u16, 1, 2, 0x7fff, 0x8000, 0x8001, u16::MAX];
    for delta in distances {
        let gap = delta.cast_signed().unsigned_abs();
        let pairs = radii.into_iter().flat_map(|a| radii.map(|b| [a, b]));
        for [a, b] in pairs {
            let body = figure([delta, delta], [a, a]);
            let other = figure([0, 0], [b, b]);
            let door_rule = gap < a || gap.wrapping_sub(a) < b;
            let tail_rule = u32::from(gap) < u32::from(a) + u32::from(b);
            let movement_rule = gap < a.wrapping_add(b);
            assert_eq!(has_radii_overlap(body, other), door_rule);
            assert_eq!(has_radii_overlap(body, other), tail_rule);
            assert_eq!(is_wrapped_overlap(body, other), movement_rule);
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
    let crossed = ContactEdges {
        right: Wrapping(0xfffb),
        ..reaches_left
    };
    let beyond = ContactEdges {
        left: Wrapping(4),
        right: Wrapping(5),
        ..reaches_left
    };
    let touching = [reaches_left, crossed, beyond]
        .into_iter()
        .filter(|&edges| has_edge_contact(edges, body))
        .collect::<Vec<ContactEdges>>();
    assert_eq!(touching, [reaches_left]);
}

#[test]
fn vector_schema_rejects_unknown_keys_and_capabilities() {
    assert_ne!(
        toml::from_str::<Suite>("vector = []\nunknown = true").err(),
        None
    );
    assert_eq!(
        toml::from_str::<Shot>("kind = 'Missile'")
            .ok()
            .map(Shot::contact),
        None
    );
    assert_eq!(
        toml::from_str::<Shot>(
            "kind = 'Power'\ncentre = [0, 0]\nradius = [0, 0]\nconsumed = 'Consumed'"
        )
        .map(Shot::contact)
        .unwrap(),
        ContactShot::Power {
            figure: Hitbox {
                centre: Pair {
                    x: Wrapping(0),
                    y: Wrapping(0)
                },
                radius: Pair {
                    x: Wrapping(0),
                    y: Wrapping(0)
                },
            },
            consumed: ShotConsumption::Consumed,
        },
    );
    assert_eq!(
        toml::from_str::<Shot>(
            "kind = 'Power'\ncentre = [0, 0]\nradius = [0, 0]\nconsumed = false"
        )
        .ok()
        .map(Shot::contact),
        None
    );
}

#[test]
fn contact_conditions_require_named_values() {
    let source = r#"
actor_updates = "Enabled"
interactions = "Enabled"
samus_time = "Running"
enemies_time = "Running"
processing_membership = "Present"
protection = 0
"#;
    assert_eq!(
        toml::from_str::<Conditions>(source).unwrap().facts(),
        ContactConditions {
            actor_updates: ActorUpdates::Enabled,
            interactions: Interactions::Enabled,
            samus_time: ContactTime::Running,
            enemies_time: ContactTime::Running,
            processing_membership: ProcessingMembership::Present,
            protection_remaining: ProtectionFrames(0),
        },
    );
    for (key, case, boolean) in [
        ("actor_updates", "Enabled", "true"),
        ("interactions", "Enabled", "true"),
        ("samus_time", "Running", "false"),
        ("enemies_time", "Running", "false"),
        ("processing_membership", "Present", "true"),
    ] {
        let old = source.replace(
            &format!("{key} = \"{case}\""),
            &format!("{key} = {boolean}"),
        );
        assert_eq!(
            toml::from_str::<Conditions>(&old)
                .ok()
                .map(|parsed| parsed.facts()),
            None,
            "{key}"
        );
    }
}

const OTHER_RADIUS: Pair<Wrapping<u16>> = Pair {
    x: Wrapping(2),
    y: Wrapping(2),
};

#[test]
fn carried_radius_does_not_skip_the_other_axis() {
    let body = Hitbox {
        centre: Pair {
            x: Wrapping(1),
            y: Wrapping(5),
        },
        radius: Pair {
            x: Wrapping(u16::MAX),
            y: Wrapping(3),
        },
    };
    let other = |centre| Hitbox {
        centre,
        radius: OTHER_RADIUS,
    };
    let separated = other(Pair {
        x: Wrapping(0),
        y: Wrapping(0),
    });
    let one_pixel = other(Pair {
        x: Wrapping(0),
        y: Wrapping(1),
    });
    let closer = other(Pair {
        x: Wrapping(1),
        y: Wrapping(1),
    });
    let radii = [separated, one_pixel]
        .into_iter()
        .filter(|&candidate| has_radii_overlap(body, candidate))
        .collect::<Vec<Hitbox>>();
    let wrapped = [one_pixel, closer]
        .into_iter()
        .filter(|&candidate| is_wrapped_overlap(body, candidate))
        .collect::<Vec<Hitbox>>();
    assert_eq!(radii, [one_pixel]);
    assert_eq!(wrapped, [closer]);
}
