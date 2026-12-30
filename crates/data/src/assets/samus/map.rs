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

const fn expand(mut rows: &[Rows]) -> [Entry; POSES] {
    let mut map = [row(0, Body::Upright, Action::Still, Aim::Forward); POSES];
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
    use {Action as A, Aim as M, Body as B, Facing as F};
    &[
        Single(row(0x00, B::Upright, A::Still, M::Forward).facing(F::Screen)),
        Mirrored(row(0x01, B::Upright, A::Still, M::Forward)),
        Mirrored(row(0x03, B::Upright, A::Still, M::Up)),
        Mirrored(row(0x05, B::Upright, A::Still, M::UpForward)),
        Mirrored(row(0x07, B::Upright, A::Still, M::DownForward)),
        Mirrored(row(0x09, B::Upright, A::Running, M::Forward)),
        Mirrored(row(0x0B, B::Upright, A::Running, M::Forward).drawn()),
        Mirrored(row(0x0F, B::Upright, A::Running, M::UpForward)),
        Mirrored(row(0x11, B::Upright, A::Running, M::DownForward)),
        Mirrored(row(0x13, B::Upright, A::Jumping, M::Forward).drawn()),
        Mirrored(row(0x15, B::Upright, A::Jumping, M::Up)),
        Mirrored(row(0x17, B::Upright, A::Jumping, M::Down)),
        Mirrored(row(0x19, B::Upright, A::Spinning, M::Forward)),
        Mirrored(row(0x1B, B::Upright, A::Spinning, M::Forward).sprite(Sprite::SpaceJump)),
        Single(row(0x1D, B::Ball, A::Still, M::Forward)),
        Mirrored(row(0x1E, B::Ball, A::Rolling, M::Forward)),
        Mirrored(row(0x25, B::Upright, A::Turning(Turn::Ground), M::Forward).facing(F::Left)),
        Mirrored(row(0x27, B::Crouched, A::Still, M::Forward)),
        Mirrored(row(0x29, B::Upright, A::Falling, M::Forward)),
        Mirrored(row(0x2B, B::Upright, A::Falling, M::Up)),
        Mirrored(row(0x2D, B::Upright, A::Falling, M::Down)),
        Mirrored(row(0x2F, B::Upright, A::Turning(Turn::Jump), M::Forward).facing(F::Left)),
        Mirrored(row(0x31, B::Ball, A::Falling, M::Forward)),
        Mirrored(row(0x35, B::Crouched, A::Crouching, M::Forward)),
        Mirrored(row(0x37, B::Ball, A::Morphing, M::Forward)),
        Mirrored(row(0x3B, B::Upright, A::StandingUp, M::Forward)),
        Mirrored(row(0x3D, B::Crouched, A::Unmorphing, M::Forward)),
        Single(row(0x41, B::Ball, A::Still, M::Forward).facing(F::Left)),
        Mirrored(row(0x43, B::Crouched, A::Turning(Turn::Ground), M::Forward).facing(F::Left)),
        Mirrored(row(0x49, B::Upright, A::Moonwalking, M::Forward)),
        Mirrored(row(0x4B, B::Upright, A::TakingOff, M::Forward)),
        Mirrored(row(0x4D, B::Upright, A::Jumping, M::Forward)),
        Mirrored(row(0x4F, B::Upright, A::Leaping, M::Forward).facing(F::Left)),
        Mirrored(row(0x51, B::Upright, A::Jumping, M::Forward).striding()),
        Mirrored(row(0x53, B::Upright, A::Recoiling, M::Forward)),
        Mirrored(row(0x55, B::Upright, A::TakingOff, M::Up)),
        Mirrored(row(0x57, B::Upright, A::TakingOff, M::UpForward)),
        Mirrored(row(0x59, B::Upright, A::TakingOff, M::DownForward)),
        Mirrored(row(0x67, B::Upright, A::Falling, M::Forward).drawn()),
        Mirrored(row(0x69, B::Upright, A::Jumping, M::UpForward)),
        Mirrored(row(0x6B, B::Upright, A::Jumping, M::DownForward)),
        Mirrored(row(0x6D, B::Upright, A::Falling, M::UpForward)),
        Mirrored(row(0x6F, B::Upright, A::Falling, M::DownForward)),
        Mirrored(row(0x71, B::Crouched, A::Still, M::UpForward)),
        Mirrored(row(0x73, B::Crouched, A::Still, M::DownForward)),
        Mirrored(row(0x75, B::Upright, A::Moonwalking, M::UpForward)),
        Mirrored(row(0x77, B::Upright, A::Moonwalking, M::DownForward)),
        Mirrored(row(0x79, B::SpringBall, A::Still, M::Forward)),
        Mirrored(row(0x7B, B::SpringBall, A::Rolling, M::Forward)),
        Mirrored(row(0x7D, B::SpringBall, A::Falling, M::Forward)),
        Mirrored(row(0x7F, B::SpringBall, A::Jumping, M::Forward)),
        Mirrored(row(0x81, B::Upright, A::Spinning, M::Forward).sprite(Sprite::ScrewAttack)),
        Mirrored(row(0x83, B::Upright, A::WallJumping, M::Forward)),
        Mirrored(row(0x85, B::Crouched, A::Still, M::Up)),
        Mirrored(row(0x87, B::Upright, A::Turning(Turn::Fall), M::Forward).facing(F::Left)),
        Mirrored(row(0x89, B::Upright, A::AgainstWall, M::Forward)),
        Mirrored(row(0x8B, B::Upright, A::Turning(Turn::Ground), M::Up).facing(F::Left)),
        Mirrored(row(0x8D, B::Upright, A::Turning(Turn::Ground), M::DownForward).facing(F::Left)),
        Mirrored(row(0x8F, B::Upright, A::Turning(Turn::Jump), M::Up).facing(F::Left)),
        Mirrored(row(0x91, B::Upright, A::Turning(Turn::Jump), M::Down).facing(F::Left)),
        Mirrored(row(0x93, B::Upright, A::Turning(Turn::Fall), M::Up).facing(F::Left)),
        Mirrored(row(0x95, B::Upright, A::Turning(Turn::Fall), M::Down).facing(F::Left)),
        Mirrored(row(0x97, B::Crouched, A::Turning(Turn::Ground), M::Up).facing(F::Left)),
        Mirrored(row(0x99, B::Crouched, A::Turning(Turn::Ground), M::DownForward).facing(F::Left)),
        Single(
            row(0x9B, B::Upright, A::Still, M::Forward)
                .facing(F::Screen)
                .sprite(Sprite::OtherSuit),
        ),
        Mirrored(row(0x9C, B::Upright, A::Turning(Turn::Ground), M::UpForward).facing(F::Left)),
        Mirrored(row(0x9E, B::Upright, A::Turning(Turn::Jump), M::UpForward).facing(F::Left)),
        Mirrored(row(0xA0, B::Upright, A::Turning(Turn::Fall), M::UpForward).facing(F::Left)),
        Mirrored(row(0xA2, B::Crouched, A::Turning(Turn::Ground), M::UpForward).facing(F::Left)),
        Mirrored(row(
            0xA4,
            B::Upright,
            A::Landing(LandedFrom::Jump),
            M::Forward,
        )),
        Mirrored(row(
            0xA6,
            B::Upright,
            A::Landing(LandedFrom::Spin),
            M::Forward,
        )),
        Mirrored(row(0xBF, B::Upright, A::Turning(Turn::MoonwalkJump), M::Forward).facing(F::Left)),
        Mirrored(
            row(
                0xC1,
                B::Upright,
                A::Turning(Turn::MoonwalkJump),
                M::UpForward,
            )
            .facing(F::Left),
        ),
        Mirrored(
            row(
                0xC3,
                B::Upright,
                A::Turning(Turn::MoonwalkJump),
                M::DownForward,
            )
            .facing(F::Left),
        ),
        Mirrored(row(0xCF, B::Upright, A::AgainstWall, M::UpForward)),
        Mirrored(row(0xD1, B::Upright, A::AgainstWall, M::DownForward)),
        Mirrored(row(0xE0, B::Upright, A::Landing(LandedFrom::Jump), M::Up)),
        Mirrored(row(
            0xE2,
            B::Upright,
            A::Landing(LandedFrom::Jump),
            M::UpForward,
        )),
        Mirrored(row(
            0xE4,
            B::Upright,
            A::Landing(LandedFrom::Jump),
            M::DownForward,
        )),
        Mirrored(row(0xE6, B::Upright, A::Landing(LandedFrom::Jump), M::Forward).drawn()),
        Mirrored(row(0xF1, B::Crouched, A::Crouching, M::Up)),
        Mirrored(row(0xF3, B::Crouched, A::Crouching, M::UpForward)),
        Mirrored(row(0xF5, B::Crouched, A::Crouching, M::DownForward)),
        Mirrored(row(0xF7, B::Upright, A::StandingUp, M::Up)),
        Mirrored(row(0xF9, B::Upright, A::StandingUp, M::UpForward)),
        Mirrored(row(0xFB, B::Upright, A::StandingUp, M::DownForward)),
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
