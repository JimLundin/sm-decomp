use crate::pose::PoseId;
use player::appearance::Figure;
use player::pose::{Action, Aim, Body, Gun, LandedFrom, Legs, Pose, Sprite, Turn};
use std::collections::HashMap;
use std::sync::LazyLock;
use types::Facing;

#[must_use]
pub fn shown_as(pose: Pose) -> Pose {
    let turning = matches!(pose.action, Action::Turning(_));
    let in_the_air = matches!(pose.action, Action::Turning(Turn::Jump | Turn::Fall));
    let aim = match pose.aim {
        Aim::DownForward if in_the_air => Aim::Down,
        Aim::Down if turning && pose.body == Body::Crouched => Aim::DownForward,
        Aim::Down | Aim::DownForward | Aim::Forward | Aim::Up | Aim::UpForward => pose.aim,
    };
    Pose { aim, ..pose }
}

pub(super) fn shown_figure(figure: Figure) -> Figure {
    let pose = shown_as(figure.pose);
    let sprite = match figure.sprite {
        Sprite::SpaceJump | Sprite::ScrewAttack if pose.action == Action::Spinning => figure.sprite,
        Sprite::OtherSuit if pose.facing == Facing::Screen => Sprite::OtherSuit,
        Sprite::Plain | Sprite::SpaceJump | Sprite::ScrewAttack | Sprite::OtherSuit => {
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

    const fn drawn(mut self) -> Self {
        self.key.gun = Gun::Drawn;
        self
    }

    const fn striding(mut self) -> Self {
        self.key.legs = Legs::Striding;
        self
    }

    const fn facing(mut self, facing: Facing) -> Self {
        self.key.facing = facing;
        self
    }

    const fn sprite(mut self, sprite: Sprite) -> Self {
        self.sprite = sprite;
        self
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

const fn expand(mut rows: &[Rows]) -> [Entry; 168] {
    let mut map = [row(0, Body::Upright, Action::Still, Aim::Forward); 168];
    let mut output: &mut [Entry] = &mut map;
    while let [head, tail @ ..] = rows {
        output = match (head, output) {
            (Rows::Single(entry), [next, rest @ ..]) => {
                *next = *entry;
                rest
            }
            (Rows::Mirrored(entry), [next, mirror, rest @ ..]) => {
                *next = *entry;
                let mut other = *entry;
                other.id = PoseId(entry.id.0.wrapping_add(1));
                assert!(!matches!(entry.key.facing, Facing::Screen));
                other.key.facing = entry.key.facing.back();
                *mirror = other;
                rest
            }
            (_, rest) => {
                assert!(rows.is_empty(), "too many native pose rows");
                rest
            }
        };
        rows = tail;
    }
    assert!(output.is_empty(), "missing native pose rows");
    map
}

#[rustfmt::skip]
pub const MAP: [Entry; 168] = {
    use Rows::{Mirrored, Single};
    use {Action as A, Aim as M, Body as B, Facing as F};
    expand(&[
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
        Single(row(0x9B, B::Upright, A::Still, M::Forward).facing(F::Screen).sprite(Sprite::OtherSuit)),
        Mirrored(row(0x9C, B::Upright, A::Turning(Turn::Ground), M::UpForward).facing(F::Left)),
        Mirrored(row(0x9E, B::Upright, A::Turning(Turn::Jump), M::UpForward).facing(F::Left)),
        Mirrored(row(0xA0, B::Upright, A::Turning(Turn::Fall), M::UpForward).facing(F::Left)),
        Mirrored(row(0xA2, B::Crouched, A::Turning(Turn::Ground), M::UpForward).facing(F::Left)),
        Mirrored(row(0xA4, B::Upright, A::Landing(LandedFrom::Jump), M::Forward)),
        Mirrored(row(0xA6, B::Upright, A::Landing(LandedFrom::Spin), M::Forward)),
        Mirrored(row(0xBF, B::Upright, A::Turning(Turn::MoonwalkJump), M::Forward).facing(F::Left)),
        Mirrored(row(0xC1, B::Upright, A::Turning(Turn::MoonwalkJump), M::UpForward).facing(F::Left)),
        Mirrored(row(0xC3, B::Upright, A::Turning(Turn::MoonwalkJump), M::DownForward).facing(F::Left)),
        Mirrored(row(0xCF, B::Upright, A::AgainstWall, M::UpForward)),
        Mirrored(row(0xD1, B::Upright, A::AgainstWall, M::DownForward)),
        Mirrored(row(0xE0, B::Upright, A::Landing(LandedFrom::Jump), M::Up)),
        Mirrored(row(0xE2, B::Upright, A::Landing(LandedFrom::Jump), M::UpForward)),
        Mirrored(row(0xE4, B::Upright, A::Landing(LandedFrom::Jump), M::DownForward)),
        Mirrored(row(0xE6, B::Upright, A::Landing(LandedFrom::Jump), M::Forward).drawn()),
        Mirrored(row(0xF1, B::Crouched, A::Crouching, M::Up)),
        Mirrored(row(0xF3, B::Crouched, A::Crouching, M::UpForward)),
        Mirrored(row(0xF5, B::Crouched, A::Crouching, M::DownForward)),
        Mirrored(row(0xF7, B::Upright, A::StandingUp, M::Up)),
        Mirrored(row(0xF9, B::Upright, A::StandingUp, M::UpForward)),
        Mirrored(row(0xFB, B::Upright, A::StandingUp, M::DownForward)),
    ])
};

struct NativePoses {
    by_id: [Option<Figure>; 256],
    by_figure: HashMap<Figure, PoseId>,
    sprites_per_pose: HashMap<Pose, usize>,
}

static INDEX: LazyLock<NativePoses> = LazyLock::new(|| {
    let mut by_id = [None; 256];
    let mut by_figure = HashMap::with_capacity(MAP.len());
    let mut sprites_per_pose = HashMap::with_capacity(MAP.len());
    for entry in MAP {
        let figure = entry.figure();
        let previous = by_id
            .get_mut(usize::from(entry.id.0))
            .map(|slot| slot.replace(figure));
        assert_eq!(previous, Some(None), "invalid or duplicate native pose ID");
        let previous = by_figure.insert(figure, entry.id);
        assert!(previous.is_none(), "duplicate native pose figure");
        let count = sprites_per_pose.entry(entry.key).or_insert(0_usize);
        *count = count.wrapping_add(1);
    }
    NativePoses {
        by_id,
        by_figure,
        sprites_per_pose,
    }
});

#[must_use]
pub fn key_of(id: PoseId) -> Option<Pose> {
    figure_of(id).map(|figure| figure.pose)
}

#[must_use]
pub fn figure_of(id: PoseId) -> Option<Figure> {
    INDEX.by_id.get(usize::from(id.0)).copied().flatten()
}

#[must_use]
pub fn id_of(pose: Pose, sprite: Sprite) -> Option<PoseId> {
    let shown = shown_figure(Figure { pose, sprite });
    INDEX.by_figure.get(&shown).copied()
}

pub(super) fn has_figure(figure: Figure) -> bool {
    INDEX.by_figure.contains_key(&figure)
}

pub(super) fn sprite_count(pose: Pose) -> usize {
    INDEX.sprites_per_pose.get(&pose).copied().unwrap_or(1)
}
