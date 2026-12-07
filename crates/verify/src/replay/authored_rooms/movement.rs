use core::num::Wrapping;
use game::production::{
    MovementContent, MovementFrame, MovementInputs, PoseContent, ProductionOutputs,
    world::MovementWorld,
};
use player::movement::Samus;
use player::pose::Pose;
use serde::Deserialize;
use types::{Buttons, Fixed, Radius, Touch, ZERO, button, fixed};

#[derive(Deserialize)]
pub(super) struct Pad {
    #[serde(rename = "pad")]
    held: Vec<Button>,
    #[serde(default)]
    pressed: Vec<Button>,
    jump_pressed: bool,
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

fn buttons(buttons: &[Button]) -> Buttons {
    buttons.iter().fold(Buttons::default(), |bits, label| {
        let mask = match label {
            Button::AimDown => button::AIM_DOWN,
            Button::Jump => button::JUMP,
            Button::Left => button::LEFT,
            Button::Right => button::RIGHT,
            Button::Run => button::RUN,
        };
        Buttons(bits.0 | mask.0)
    })
}

pub(super) fn fixed_value(encoded: &str) -> Fixed {
    let digits = encoded.trim_start_matches(['+', '-']);
    let (whole, fraction) = digits.split_once('.').unwrap();
    let magnitude = fixed(
        Wrapping(u16::from_str_radix(whole, 16).unwrap()),
        u16::from_str_radix(fraction, 16).unwrap(),
    );
    if encoded.starts_with('-') {
        ZERO - magnitude
    } else {
        magnitude
    }
}

pub(super) fn advance(
    samus: Samus,
    radius: Radius,
    next: Option<(Pose, Radius)>,
    pad: &Pad,
    world: &MovementWorld,
) -> (Samus, Vec<Touch>) {
    let poses = data::assets::samus::map::MAP
        .iter()
        .map(|entry| entry.key)
        .chain([samus.pose])
        .chain(next.map(|(pose, _)| pose))
        .map(|pose| PoseContent {
            pose,
            radius: next.filter(|(p, _)| *p == pose).map_or(radius, |(_, r)| r),
            cannon_heading: None,
        })
        .collect();
    let (mut owner, _, _) =
        super::super::admission::admit_movement(samus, MovementContent::new(poses).unwrap())
            .unwrap();
    let mut pressed = buttons(&pad.pressed);
    if pad.jump_pressed {
        pressed.0 |= button::JUMP.0;
    }
    let inputs = MovementInputs {
        sprite_before_movement: player::pose::Sprite::Plain,
        cinematic_active: false,
        pad: buttons(&pad.held),
        pressed,
        items: types::Set::default(),
        spin_turned_far: false,
        elevator_moving: false,
        parity: types::Parity::Even,
        animation_ends: None,
    };
    let ProductionOutputs::Systems(bus) = owner
        .advance(
            MovementFrame {
                inputs,
                world: world.whole(),
            }
            .into(),
        )
        .unwrap()
    else {
        panic!("movement output")
    };
    let outcome = bus.movement.expect("movement output");
    let samus = owner
        .world()
        .and_then(|world| world.movement)
        .expect("movement owner");
    (samus, outcome.reached)
}
