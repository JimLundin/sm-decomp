use types::save_files::{Binding, Control, ControlBindings};
use types::{Buttons, ControllerButton, Set, button};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerSample {
    pub held: Set<ControllerButton>,
    pub pressed: Set<ControllerButton>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementActions {
    pub held: Buttons,
    pub pressed: Buttons,
}

const DIRECTIONS: [(ControllerButton, Buttons); 4] = [
    (ControllerButton::Left, button::LEFT),
    (ControllerButton::Right, button::RIGHT),
    (ControllerButton::Up, button::UP),
    (ControllerButton::Down, button::DOWN),
];

const MOVEMENT_BINDINGS: [(Control, Buttons); 5] = [
    (Control::Run, button::RUN),
    (Control::Jump, button::JUMP),
    (Control::Shoot, button::SHOOT),
    (Control::AimUp, button::AIM_UP),
    (Control::AimDown, button::AIM_DOWN),
];

impl ControllerSample {
    pub fn movement_actions(&self, bindings: &ControlBindings) -> Result<MovementActions, Control> {
        let mut actions = MovementActions {
            held: Buttons::default(),
            pressed: Buttons::default(),
        };
        for (button, action) in DIRECTIONS {
            actions.add(self, button, action);
        }
        for (control, action) in MOVEMENT_BINDINGS {
            actions.add(self, bound_button(bindings, control)?, action);
        }
        Ok(actions)
    }
}

impl MovementActions {
    fn add(&mut self, sample: &ControllerSample, button: ControllerButton, action: Buttons) {
        if sample.held.contains(button) {
            self.held = self.held.union(action);
        }
        if sample.pressed.contains(button) {
            self.pressed = self.pressed.union(action);
        }
    }
}

pub fn bound_button(
    bindings: &ControlBindings,
    control: Control,
) -> Result<ControllerButton, Control> {
    match bindings[control] {
        Binding::Button(button) => Ok(button),
        Binding::Unrecognized(_) => Err(control),
    }
}
