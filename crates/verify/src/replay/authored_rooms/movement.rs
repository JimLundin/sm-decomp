#![cfg(test)]

use data::assets::samus::PoseContent;
use game::production::{MovementContent, MovementFrame, MovementInputs, world::MovementWorld};
use player::movement::Samus;
use player::pose::Pose;
use serde::Deserialize;
use types::{Buttons, Radius, Touch, button};

#[derive(Clone, Copy, Deserialize)]
enum JumpPress {
    Absent,
    Pressed,
}

#[derive(Deserialize)]
pub(crate) struct Pad {
    #[serde(rename = "pad")]
    held: Vec<Button>,
    #[serde(default)]
    pressed: Vec<Button>,
    jump_pressed: JumpPress,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Button {
    AimDown,
    Jump,
    Left,
    Right,
    Run,
}

impl Button {
    const fn mask(self) -> Buttons {
        match self {
            Self::AimDown => button::AIM_DOWN,
            Self::Jump => button::JUMP,
            Self::Left => button::LEFT,
            Self::Right => button::RIGHT,
            Self::Run => button::RUN,
        }
    }
}

fn buttons(buttons: &[Button]) -> Buttons {
    buttons
        .iter()
        .copied()
        .map(Button::mask)
        .fold(Buttons::default(), Buttons::union)
}

#[derive(Clone, Copy)]
pub(crate) struct NextPose {
    pub pose: Pose,
    pub radius: Radius,
}

#[derive(Clone, Copy)]
pub(crate) struct PoseChange {
    pub radius: Radius,
    pub next: Option<NextPose>,
}

pub(crate) struct MovementTurn {
    pub samus: Samus,
    pub reached: Vec<Touch>,
}

fn next_radius(pose: Pose, change: PoseChange) -> Radius {
    match change.next {
        Some(next) if next.pose == pose => next.radius,
        Some(_) | None => change.radius,
    }
}

pub(crate) fn advance(
    samus: Samus,
    change: PoseChange,
    pad: &Pad,
    world: &MovementWorld,
) -> MovementTurn {
    let next = change.next;
    let mut known = std::collections::HashSet::new();
    let poses = data::assets::samus::map::MAP
        .iter()
        .map(|entry| entry.key)
        .chain([samus.pose])
        .chain(next.map(|candidate| candidate.pose))
        .filter(|&pose| known.insert(pose))
        .map(|pose| PoseContent {
            pose,
            radius: next_radius(pose, change),
            cannon_heading: None,
        })
        .collect();
    let mut owner =
        super::super::admission::admit_movement(samus, MovementContent::new(poses).unwrap())
            .unwrap();
    let buttons_pressed = buttons(&pad.pressed);
    let pressed = if matches!(pad.jump_pressed, JumpPress::Pressed) {
        buttons_pressed.union(button::JUMP)
    } else {
        buttons_pressed
    };
    let inputs = MovementInputs {
        sprite_before_movement: player::pose::Sprite::Plain,
        cinematic: player::movement::MovementCinematic::Inactive,
        pad: buttons(&pad.held),
        pressed,
        items: types::Set::default(),
        spin_turn: player::appearance::SpinTurn::NotFarEnough,
        elevator: player::movement::ElevatorMotion::Held,
        parity: types::Parity::Even,
        animation_ends: None,
    };
    let bus = owner
        .advance(MovementFrame { inputs, world }.into())
        .unwrap();
    let outcome = bus.movement.expect("movement output");
    let movement = owner.world().movement.expect("movement owner");
    MovementTurn {
        samus: movement,
        reached: outcome.reached_touches().collect(),
    }
}
