use crate::pose::PoseId;
use player::appearance::Figure;
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use std::collections::HashMap;
use types::Facing;

const AIRBORNE_TURN_ART: Aim = Aim::Down;
const CROUCHED_TURN_ART: Aim = Aim::DownForward;

#[must_use]
pub const fn shown_as(pose: Pose) -> Pose {
    let aim = match (pose.aim, pose.action, pose.body) {
        (Aim::DownForward, Action::Turning(Turn::Jump | Turn::Fall), _) => AIRBORNE_TURN_ART,
        (Aim::Down, Action::Turning(_), Body::Crouched) => CROUCHED_TURN_ART,
        (Aim::Down | Aim::DownForward | Aim::Forward | Aim::Up | Aim::UpForward, _, _) => pose.aim,
    };
    Pose { aim, ..pose }
}

pub(super) const fn shown_figure(figure: Figure) -> Figure {
    let pose = shown_as(figure.pose);
    let sprite = match (figure.sprite, pose.action, pose.facing) {
        (Sprite::SpaceJump | Sprite::ScrewAttack, Action::Spinning, _)
        | (Sprite::OtherSuit, _, Facing::Screen) => figure.sprite,
        (Sprite::Plain | Sprite::SpaceJump | Sprite::ScrewAttack | Sprite::OtherSuit, _, _) => {
            Sprite::Plain
        }
    };
    Figure { pose, sprite }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: PoseId,
    pub key: Pose,
    pub sprite: Sprite,
}

impl Entry {
    #[must_use]
    pub const fn figure(self) -> Figure {
        Figure {
            pose: self.key,
            sprite: self.sprite,
        }
    }

    const fn drawn(self) -> Self {
        let key = self.key;
        Self {
            key: Pose {
                gun: Gun::Drawn,
                ..key
            },
            ..self
        }
    }

    const fn striding(self) -> Self {
        let key = self.key;
        Self {
            key: Pose {
                legs: Legs::Striding,
                ..key
            },
            ..self
        }
    }

    const fn facing(self, facing: Facing) -> Self {
        let key = self.key;
        Self {
            key: Pose { facing, ..key },
            ..self
        }
    }

    const fn sprite(self, sprite: Sprite) -> Self {
        Self { sprite, ..self }
    }
}

const fn row(id: u16, body: Body, action: Action, aim: Aim) -> Entry {
    Entry {
        id: PoseId(id),
        key: Pose {
            body,
            action,
            facing: Facing::Right,
            aim,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        sprite: Sprite::Plain,
    }
}

enum Rows {
    Single(Entry),
    Mirrored(Entry),
}

const POSES: usize = 168;

const fn first_disorder(mut entries: &[Entry]) -> Option<PoseId> {
    while let [previous, rest @ ..] = entries {
        if is_unordered(previous.id, rest) {
            return Some(previous.id);
        }
        entries = rest;
    }
    None
}

const fn is_unordered(PoseId(previous): PoseId, rest: &[Entry]) -> bool {
    matches!(rest, [next, ..] if previous >= next.id.0)
}

const fn slots(rows: &[Rows]) -> usize {
    match rows {
        [head, tail @ ..] => head.slots().strict_add(slots(tail)),
        [] => 0,
    }
}

impl Rows {
    const fn slots(&self) -> usize {
        match self {
            Self::Single(_) => 1,
            Self::Mirrored(_) => 2,
        }
    }

    const fn is_screen_mirror(&self) -> bool {
        matches!(
            self,
            Self::Mirrored(Entry {
                key: Pose {
                    facing: Facing::Screen,
                    ..
                },
                ..
            })
        )
    }
}

const fn has_screen_mirror(rows: &[Rows]) -> bool {
    matches!(rows, [head, tail @ ..] if head.is_screen_mirror() || has_screen_mirror(tail))
}

const UNFILLED: Entry = row(0, Body::Upright, Action::Still, Aim::Forward);

const fn expand(mut rows: &[Rows]) -> [Entry; POSES] {
    let mut map = [UNFILLED; POSES];
    let mut output = map.as_mut_slice();
    while let [head, tail @ ..] = rows {
        output = match (head, output) {
            (&Rows::Single(entry), [next, rest @ ..]) => {
                *next = entry;
                rest
            }
            (&Rows::Mirrored(entry), [next, mirror, rest @ ..]) => {
                *next = entry;
                let PoseId(id) = entry.id;
                *mirror = Entry {
                    id: PoseId(id.strict_add(1)),
                    ..entry.facing(entry.key.facing.back())
                };
                rest
            }
            (_, rest) => rest,
        };
        rows = tail;
    }
    map
}

pub const MAP: [Entry; 168] = {
    assert!(slots(ROWS) <= POSES, "too many native pose rows");
    assert!(slots(ROWS) >= POSES, "missing native pose rows");
    assert!(
        !has_screen_mirror(ROWS),
        "a screen-facing pose has no mirror"
    );
    let map = expand(ROWS);
    assert!(
        first_disorder(&map).is_none(),
        "native poses are out of id order"
    );
    map
};

const ROWS: &[Rows] = {
    use Rows::{Mirrored, Single};
    &[
        Single(row(0x00, Body::Upright, Action::Still, Aim::Forward).facing(Facing::Screen)),
        Mirrored(row(0x01, Body::Upright, Action::Still, Aim::Forward)),
        Mirrored(row(0x03, Body::Upright, Action::Still, Aim::Up)),
        Mirrored(row(0x05, Body::Upright, Action::Still, Aim::UpForward)),
        Mirrored(row(0x07, Body::Upright, Action::Still, Aim::DownForward)),
        Mirrored(row(0x09, Body::Upright, Action::Running, Aim::Forward)),
        Mirrored(row(0x0B, Body::Upright, Action::Running, Aim::Forward).drawn()),
        Mirrored(row(0x0F, Body::Upright, Action::Running, Aim::UpForward)),
        Mirrored(row(0x11, Body::Upright, Action::Running, Aim::DownForward)),
        Mirrored(row(0x13, Body::Upright, Action::Jumping, Aim::Forward).drawn()),
        Mirrored(row(0x15, Body::Upright, Action::Jumping, Aim::Up)),
        Mirrored(row(0x17, Body::Upright, Action::Jumping, Aim::Down)),
        Mirrored(row(0x19, Body::Upright, Action::Spinning, Aim::Forward)),
        Mirrored(
            row(0x1B, Body::Upright, Action::Spinning, Aim::Forward).sprite(Sprite::SpaceJump),
        ),
        Single(row(0x1D, Body::Ball, Action::Still, Aim::Forward)),
        Mirrored(row(0x1E, Body::Ball, Action::Rolling, Aim::Forward)),
        Mirrored(
            row(
                0x25,
                Body::Upright,
                Action::Turning(Turn::Ground),
                Aim::Forward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(0x27, Body::Crouched, Action::Still, Aim::Forward)),
        Mirrored(row(0x29, Body::Upright, Action::Falling, Aim::Forward)),
        Mirrored(row(0x2B, Body::Upright, Action::Falling, Aim::Up)),
        Mirrored(row(0x2D, Body::Upright, Action::Falling, Aim::Down)),
        Mirrored(
            row(
                0x2F,
                Body::Upright,
                Action::Turning(Turn::Jump),
                Aim::Forward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(0x31, Body::Ball, Action::Falling, Aim::Forward)),
        Mirrored(row(0x35, Body::Crouched, Action::Crouching, Aim::Forward)),
        Mirrored(row(0x37, Body::Ball, Action::Morphing, Aim::Forward)),
        Mirrored(row(0x3B, Body::Upright, Action::StandingUp, Aim::Forward)),
        Mirrored(row(0x3D, Body::Crouched, Action::Unmorphing, Aim::Forward)),
        Single(row(0x41, Body::Ball, Action::Still, Aim::Forward).facing(Facing::Left)),
        Mirrored(
            row(
                0x43,
                Body::Crouched,
                Action::Turning(Turn::Ground),
                Aim::Forward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(0x49, Body::Upright, Action::Moonwalking, Aim::Forward)),
        Mirrored(row(0x4B, Body::Upright, Action::TakingOff, Aim::Forward)),
        Mirrored(row(0x4D, Body::Upright, Action::Jumping, Aim::Forward)),
        Mirrored(row(0x4F, Body::Upright, Action::Leaping, Aim::Forward).facing(Facing::Left)),
        Mirrored(row(0x51, Body::Upright, Action::Jumping, Aim::Forward).striding()),
        Mirrored(row(0x53, Body::Upright, Action::Recoiling, Aim::Forward)),
        Mirrored(row(0x55, Body::Upright, Action::TakingOff, Aim::Up)),
        Mirrored(row(0x57, Body::Upright, Action::TakingOff, Aim::UpForward)),
        Mirrored(row(
            0x59,
            Body::Upright,
            Action::TakingOff,
            Aim::DownForward,
        )),
        Mirrored(row(0x67, Body::Upright, Action::Falling, Aim::Forward).drawn()),
        Mirrored(row(0x69, Body::Upright, Action::Jumping, Aim::UpForward)),
        Mirrored(row(0x6B, Body::Upright, Action::Jumping, Aim::DownForward)),
        Mirrored(row(0x6D, Body::Upright, Action::Falling, Aim::UpForward)),
        Mirrored(row(0x6F, Body::Upright, Action::Falling, Aim::DownForward)),
        Mirrored(row(0x71, Body::Crouched, Action::Still, Aim::UpForward)),
        Mirrored(row(0x73, Body::Crouched, Action::Still, Aim::DownForward)),
        Mirrored(row(
            0x75,
            Body::Upright,
            Action::Moonwalking,
            Aim::UpForward,
        )),
        Mirrored(row(
            0x77,
            Body::Upright,
            Action::Moonwalking,
            Aim::DownForward,
        )),
        Mirrored(row(0x79, Body::SpringBall, Action::Still, Aim::Forward)),
        Mirrored(row(0x7B, Body::SpringBall, Action::Rolling, Aim::Forward)),
        Mirrored(row(0x7D, Body::SpringBall, Action::Falling, Aim::Forward)),
        Mirrored(row(0x7F, Body::SpringBall, Action::Jumping, Aim::Forward)),
        Mirrored(
            row(0x81, Body::Upright, Action::Spinning, Aim::Forward).sprite(Sprite::ScrewAttack),
        ),
        Mirrored(row(0x83, Body::Upright, Action::WallJumping, Aim::Forward)),
        Mirrored(row(0x85, Body::Crouched, Action::Still, Aim::Up)),
        Mirrored(
            row(
                0x87,
                Body::Upright,
                Action::Turning(Turn::Fall),
                Aim::Forward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(0x89, Body::Upright, Action::AgainstWall, Aim::Forward)),
        Mirrored(
            row(0x8B, Body::Upright, Action::Turning(Turn::Ground), Aim::Up).facing(Facing::Left),
        ),
        Mirrored(
            row(
                0x8D,
                Body::Upright,
                Action::Turning(Turn::Ground),
                Aim::DownForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(0x8F, Body::Upright, Action::Turning(Turn::Jump), Aim::Up).facing(Facing::Left),
        ),
        Mirrored(
            row(0x91, Body::Upright, Action::Turning(Turn::Jump), Aim::Down).facing(Facing::Left),
        ),
        Mirrored(
            row(0x93, Body::Upright, Action::Turning(Turn::Fall), Aim::Up).facing(Facing::Left),
        ),
        Mirrored(
            row(0x95, Body::Upright, Action::Turning(Turn::Fall), Aim::Down).facing(Facing::Left),
        ),
        Mirrored(
            row(0x97, Body::Crouched, Action::Turning(Turn::Ground), Aim::Up).facing(Facing::Left),
        ),
        Mirrored(
            row(
                0x99,
                Body::Crouched,
                Action::Turning(Turn::Ground),
                Aim::DownForward,
            )
            .facing(Facing::Left),
        ),
        Single(
            row(0x9B, Body::Upright, Action::Still, Aim::Forward)
                .facing(Facing::Screen)
                .sprite(Sprite::OtherSuit),
        ),
        Mirrored(
            row(
                0x9C,
                Body::Upright,
                Action::Turning(Turn::Ground),
                Aim::UpForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(
                0x9E,
                Body::Upright,
                Action::Turning(Turn::Jump),
                Aim::UpForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(
                0xA0,
                Body::Upright,
                Action::Turning(Turn::Fall),
                Aim::UpForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(
                0xA2,
                Body::Crouched,
                Action::Turning(Turn::Ground),
                Aim::UpForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(
            0xA4,
            Body::Upright,
            Action::Landing(LandedFrom::Jump),
            Aim::Forward,
        )),
        Mirrored(row(
            0xA6,
            Body::Upright,
            Action::Landing(LandedFrom::Spin),
            Aim::Forward,
        )),
        Mirrored(
            row(
                0xBF,
                Body::Upright,
                Action::Turning(Turn::MoonwalkJump),
                Aim::Forward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(
                0xC1,
                Body::Upright,
                Action::Turning(Turn::MoonwalkJump),
                Aim::UpForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(
            row(
                0xC3,
                Body::Upright,
                Action::Turning(Turn::MoonwalkJump),
                Aim::DownForward,
            )
            .facing(Facing::Left),
        ),
        Mirrored(row(
            0xCF,
            Body::Upright,
            Action::AgainstWall,
            Aim::UpForward,
        )),
        Mirrored(row(
            0xD1,
            Body::Upright,
            Action::AgainstWall,
            Aim::DownForward,
        )),
        Mirrored(row(
            0xE0,
            Body::Upright,
            Action::Landing(LandedFrom::Jump),
            Aim::Up,
        )),
        Mirrored(row(
            0xE2,
            Body::Upright,
            Action::Landing(LandedFrom::Jump),
            Aim::UpForward,
        )),
        Mirrored(row(
            0xE4,
            Body::Upright,
            Action::Landing(LandedFrom::Jump),
            Aim::DownForward,
        )),
        Mirrored(
            row(
                0xE6,
                Body::Upright,
                Action::Landing(LandedFrom::Jump),
                Aim::Forward,
            )
            .drawn(),
        ),
        Mirrored(row(0xF1, Body::Crouched, Action::Crouching, Aim::Up)),
        Mirrored(row(0xF3, Body::Crouched, Action::Crouching, Aim::UpForward)),
        Mirrored(row(
            0xF5,
            Body::Crouched,
            Action::Crouching,
            Aim::DownForward,
        )),
        Mirrored(row(0xF7, Body::Upright, Action::StandingUp, Aim::Up)),
        Mirrored(row(0xF9, Body::Upright, Action::StandingUp, Aim::UpForward)),
        Mirrored(row(
            0xFB,
            Body::Upright,
            Action::StandingUp,
            Aim::DownForward,
        )),
    ]
};

#[must_use]
pub fn key_of(id: PoseId) -> Option<Pose> {
    figure_of(id).map(|figure| figure.pose)
}

const fn entry_id(entry: &Entry) -> PoseId {
    entry.id
}

#[must_use]
pub fn figure_of(id: PoseId) -> Option<Figure> {
    let index = MAP.binary_search_by_key(&id, entry_id).ok()?;
    MAP.get(index).copied().map(Entry::figure)
}

pub struct NativeFigures {
    by_figure: HashMap<Figure, PoseId>,
}

impl NativeFigures {
    pub fn from_map() -> Result<Self, Figure> {
        let mut tables = Self {
            by_figure: HashMap::with_capacity(MAP.len()),
        };
        for &entry in &MAP {
            tables.insert(entry)?;
        }
        Ok(tables)
    }

    fn insert(&mut self, entry: Entry) -> Result<(), Figure> {
        let figure = entry.figure();
        let std::collections::hash_map::Entry::Vacant(place) = self.by_figure.entry(figure) else {
            return Err(figure);
        };
        let _ = place.insert(entry.id);
        Ok(())
    }

    #[must_use]
    pub fn id_of(&self, figure: Figure) -> Option<PoseId> {
        self.by_figure.get(&shown_figure(figure)).copied()
    }

    pub(super) fn has_figure(&self, figure: Figure) -> bool {
        self.by_figure.contains_key(&figure)
    }
}

pub(super) fn sprite_counts() -> HashMap<Pose, usize> {
    MAP.iter()
        .map(|entry| (entry.key, pose_count(entry.key)))
        .collect()
}

fn pose_count(pose: Pose) -> usize {
    MAP.iter().filter(|entry| entry.key == pose).count()
}
