use crate::assets::samus::key::{
    Action, Aim, Body, Dress, Facing, Gun, LandedFrom, Legs, Pose, SpinSprite, Suit, Turn, Worn,
    shown_as,
};
use crate::pose::PoseId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub id: PoseId,
    pub key: Pose,
    pub worn: Worn,
}

impl Entry {
    const fn drawn(mut self) -> Self {
        self.key.gun = Gun::Drawn;
        self
    }

    const fn striding(mut self) -> Self {
        self.key.legs = Legs::Striding;
        self
    }

    const fn worn(mut self, worn: Worn) -> Self {
        self.worn = worn;
        self
    }
}

const fn row(id: u16, body: Body, action: Action, facing: Facing, aim: Aim) -> Entry {
    Entry {
        id: PoseId(id),
        key: Pose {
            body,
            action,
            facing,
            aim,
            gun: Gun::Stowed,
            legs: Legs::Together,
        },
        worn: Worn::Always,
    }
}

enum Rows {
    Single(Entry),
    // The opposite-facing entry has the next cartridge ID.
    Mirrored(Entry),
}

const fn expand(mut rows: &[Rows]) -> [Entry; 168] {
    let mut map = [row(
        0,
        Body::Upright,
        Action::Still,
        Facing::Screen,
        Aim::Forward,
    ); 168];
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
        Single(row(0x00, B::Upright, A::Still, F::Screen, M::Forward).worn(Worn::Suit(Suit::First))),
        Mirrored(row(0x01, B::Upright, A::Still, F::Right, M::Forward)),
        Mirrored(row(0x03, B::Upright, A::Still, F::Right, M::Up)),
        Mirrored(row(0x05, B::Upright, A::Still, F::Right, M::UpForward)),
        Mirrored(row(0x07, B::Upright, A::Still, F::Right, M::DownForward)),
        Mirrored(row(0x09, B::Upright, A::Running, F::Right, M::Forward)),
        Mirrored(row(0x0B, B::Upright, A::Running, F::Right, M::Forward).drawn()),
        Mirrored(row(0x0F, B::Upright, A::Running, F::Right, M::UpForward)),
        Mirrored(row(0x11, B::Upright, A::Running, F::Right, M::DownForward)),
        Mirrored(row(0x13, B::Upright, A::Jumping, F::Right, M::Forward).drawn()),
        Mirrored(row(0x15, B::Upright, A::Jumping, F::Right, M::Up)),
        Mirrored(row(0x17, B::Upright, A::Jumping, F::Right, M::Down)),
        Mirrored(row(0x19, B::Upright, A::Spinning, F::Right, M::Forward).worn(Worn::Spin(SpinSprite::Plain))),
        Mirrored(row(0x1B, B::Upright, A::Spinning, F::Right, M::Forward).worn(Worn::Spin(SpinSprite::SpaceJump))),
        Single(row(0x1D, B::Ball, A::Still, F::Right, M::Forward)),
        Mirrored(row(0x1E, B::Ball, A::Rolling, F::Right, M::Forward)),
        Mirrored(row(0x25, B::Upright, A::Turning(Turn::Ground), F::Left, M::Forward)),
        Mirrored(row(0x27, B::Crouched, A::Still, F::Right, M::Forward)),
        Mirrored(row(0x29, B::Upright, A::Falling, F::Right, M::Forward)),
        Mirrored(row(0x2B, B::Upright, A::Falling, F::Right, M::Up)),
        Mirrored(row(0x2D, B::Upright, A::Falling, F::Right, M::Down)),
        Mirrored(row(0x2F, B::Upright, A::Turning(Turn::Jump), F::Left, M::Forward)),
        Mirrored(row(0x31, B::Ball, A::Falling, F::Right, M::Forward)),
        Mirrored(row(0x35, B::Crouched, A::Crouching, F::Right, M::Forward)),
        Mirrored(row(0x37, B::Ball, A::Morphing, F::Right, M::Forward)),
        Mirrored(row(0x3B, B::Upright, A::StandingUp, F::Right, M::Forward)),
        Mirrored(row(0x3D, B::Crouched, A::Unmorphing, F::Right, M::Forward)),
        Single(row(0x41, B::Ball, A::Still, F::Left, M::Forward)),
        Mirrored(row(0x43, B::Crouched, A::Turning(Turn::Ground), F::Left, M::Forward)),
        Mirrored(row(0x49, B::Upright, A::Moonwalking, F::Right, M::Forward)),
        Mirrored(row(0x4B, B::Upright, A::TakingOff, F::Right, M::Forward)),
        Mirrored(row(0x4D, B::Upright, A::Jumping, F::Right, M::Forward)),
        Mirrored(row(0x4F, B::Upright, A::Leaping, F::Left, M::Forward)),
        Mirrored(row(0x51, B::Upright, A::Jumping, F::Right, M::Forward).striding()),
        Mirrored(row(0x53, B::Upright, A::Recoiling, F::Right, M::Forward)),
        Mirrored(row(0x55, B::Upright, A::TakingOff, F::Right, M::Up)),
        Mirrored(row(0x57, B::Upright, A::TakingOff, F::Right, M::UpForward)),
        Mirrored(row(0x59, B::Upright, A::TakingOff, F::Right, M::DownForward)),
        Mirrored(row(0x67, B::Upright, A::Falling, F::Right, M::Forward).drawn()),
        Mirrored(row(0x69, B::Upright, A::Jumping, F::Right, M::UpForward)),
        Mirrored(row(0x6B, B::Upright, A::Jumping, F::Right, M::DownForward)),
        Mirrored(row(0x6D, B::Upright, A::Falling, F::Right, M::UpForward)),
        Mirrored(row(0x6F, B::Upright, A::Falling, F::Right, M::DownForward)),
        Mirrored(row(0x71, B::Crouched, A::Still, F::Right, M::UpForward)),
        Mirrored(row(0x73, B::Crouched, A::Still, F::Right, M::DownForward)),
        Mirrored(row(0x75, B::Upright, A::Moonwalking, F::Right, M::UpForward)),
        Mirrored(row(0x77, B::Upright, A::Moonwalking, F::Right, M::DownForward)),
        Mirrored(row(0x79, B::SpringBall, A::Still, F::Right, M::Forward)),
        Mirrored(row(0x7B, B::SpringBall, A::Rolling, F::Right, M::Forward)),
        Mirrored(row(0x7D, B::SpringBall, A::Falling, F::Right, M::Forward)),
        Mirrored(row(0x7F, B::SpringBall, A::Jumping, F::Right, M::Forward)),
        Mirrored(row(0x81, B::Upright, A::Spinning, F::Right, M::Forward).worn(Worn::Spin(SpinSprite::ScrewAttack))),
        Mirrored(row(0x83, B::Upright, A::WallJumping, F::Right, M::Forward)),
        Mirrored(row(0x85, B::Crouched, A::Still, F::Right, M::Up)),
        Mirrored(row(0x87, B::Upright, A::Turning(Turn::Fall), F::Left, M::Forward)),
        Mirrored(row(0x89, B::Upright, A::AgainstWall, F::Right, M::Forward)),
        Mirrored(row(0x8B, B::Upright, A::Turning(Turn::Ground), F::Left, M::Up)),
        Mirrored(row(0x8D, B::Upright, A::Turning(Turn::Ground), F::Left, M::DownForward)),
        Mirrored(row(0x8F, B::Upright, A::Turning(Turn::Jump), F::Left, M::Up)),
        Mirrored(row(0x91, B::Upright, A::Turning(Turn::Jump), F::Left, M::Down)),
        Mirrored(row(0x93, B::Upright, A::Turning(Turn::Fall), F::Left, M::Up)),
        Mirrored(row(0x95, B::Upright, A::Turning(Turn::Fall), F::Left, M::Down)),
        Mirrored(row(0x97, B::Crouched, A::Turning(Turn::Ground), F::Left, M::Up)),
        Mirrored(row(0x99, B::Crouched, A::Turning(Turn::Ground), F::Left, M::DownForward)),
        Single(row(0x9B, B::Upright, A::Still, F::Screen, M::Forward).worn(Worn::Suit(Suit::VariaOrGravity))),
        Mirrored(row(0x9C, B::Upright, A::Turning(Turn::Ground), F::Left, M::UpForward)),
        Mirrored(row(0x9E, B::Upright, A::Turning(Turn::Jump), F::Left, M::UpForward)),
        Mirrored(row(0xA0, B::Upright, A::Turning(Turn::Fall), F::Left, M::UpForward)),
        Mirrored(row(0xA2, B::Crouched, A::Turning(Turn::Ground), F::Left, M::UpForward)),
        Mirrored(row(0xA4, B::Upright, A::Landing(LandedFrom::Jump), F::Right, M::Forward)),
        Mirrored(row(0xA6, B::Upright, A::Landing(LandedFrom::Spin), F::Right, M::Forward)),
        Mirrored(row(0xBF, B::Upright, A::Turning(Turn::MoonwalkJump), F::Left, M::Forward)),
        Mirrored(row(0xC1, B::Upright, A::Turning(Turn::MoonwalkJump), F::Left, M::UpForward)),
        Mirrored(row(0xC3, B::Upright, A::Turning(Turn::MoonwalkJump), F::Left, M::DownForward)),
        Mirrored(row(0xCF, B::Upright, A::AgainstWall, F::Right, M::UpForward)),
        Mirrored(row(0xD1, B::Upright, A::AgainstWall, F::Right, M::DownForward)),
        Mirrored(row(0xE0, B::Upright, A::Landing(LandedFrom::Jump), F::Right, M::Up)),
        Mirrored(row(0xE2, B::Upright, A::Landing(LandedFrom::Jump), F::Right, M::UpForward)),
        Mirrored(row(0xE4, B::Upright, A::Landing(LandedFrom::Jump), F::Right, M::DownForward)),
        Mirrored(row(0xE6, B::Upright, A::Landing(LandedFrom::Jump), F::Right, M::Forward).drawn()),
        Mirrored(row(0xF1, B::Crouched, A::Crouching, F::Right, M::Up)),
        Mirrored(row(0xF3, B::Crouched, A::Crouching, F::Right, M::UpForward)),
        Mirrored(row(0xF5, B::Crouched, A::Crouching, F::Right, M::DownForward)),
        Mirrored(row(0xF7, B::Upright, A::StandingUp, F::Right, M::Up)),
        Mirrored(row(0xF9, B::Upright, A::StandingUp, F::Right, M::UpForward)),
        Mirrored(row(0xFB, B::Upright, A::StandingUp, F::Right, M::DownForward)),
    ])
};

#[must_use]
pub fn key_of(id: PoseId) -> Option<Pose> {
    MAP.iter()
        .find(|entry| entry.id == id)
        .map(|entry| entry.key)
}

#[must_use]
pub fn shown(id: PoseId) -> Option<(Pose, Dress)> {
    let entry = MAP.iter().find(|entry| entry.id == id)?;
    let (spin, suit) = match entry.worn {
        Worn::Always => (SpinSprite::Plain, Suit::First),
        Worn::Spin(spin) => (spin, Suit::First),
        Worn::Suit(suit) => (SpinSprite::Plain, suit),
    };
    Some((entry.key, Dress { spin, suit }))
}

#[must_use]
pub fn id_of(key: Pose, dress: Dress) -> Option<PoseId> {
    let shown = shown_as(key);
    MAP.iter()
        .find(|entry| entry.key == shown && entry.worn.holds(dress))
        .map(|entry| entry.id)
}
