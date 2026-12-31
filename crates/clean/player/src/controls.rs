use serde::{Deserialize, Serialize};
use types::save_files::{Binding, Control, ControlBindings};
use types::{Buttons, ControllerButton, Set, button};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct ControllerSample {
    pub held: Set<ControllerButton>,
    pub pressed: Set<ControllerButton>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MovementActions {
    pub held: Buttons,
    pub pressed: Buttons,
}

enum InputButton {
    Fixed(ControllerButton),
    Bound(Control),
}

struct MovementBinding {
    input: InputButton,
    action: Buttons,
}

impl MovementBinding {
    const fn fixed(button: ControllerButton, action: Buttons) -> Self {
        Self {
            input: InputButton::Fixed(button),
            action,
        }
    }

    const fn bound(control: Control, action: Buttons) -> Self {
        Self {
            input: InputButton::Bound(control),
            action,
        }
    }

    fn translate(
        &self,
        actions: MovementActions,
        sample: &ControllerSample,
        bindings: &ControlBindings,
    ) -> Result<MovementActions, Control> {
        let button = match self.input {
            InputButton::Fixed(button) => button,
            InputButton::Bound(control) => bound_button(bindings, control)?,
        };
        Ok(MovementActions {
            held: self.add_to(actions.held, &sample.held, button),
            pressed: self.add_to(actions.pressed, &sample.pressed, button),
        })
    }

    fn add_to(
        &self,
        actions: Buttons,
        buttons: &Set<ControllerButton>,
        button: ControllerButton,
    ) -> Buttons {
        if buttons.contains(button) {
            actions.union(self.action)
        } else {
            actions
        }
    }
}

const MOVEMENT_BINDINGS: [MovementBinding; 9] = [
    MovementBinding::fixed(ControllerButton::Left, button::LEFT),
    MovementBinding::fixed(ControllerButton::Right, button::RIGHT),
    MovementBinding::fixed(ControllerButton::Up, button::UP),
    MovementBinding::fixed(ControllerButton::Down, button::DOWN),
    MovementBinding::bound(Control::Run, button::RUN),
    MovementBinding::bound(Control::Jump, button::JUMP),
    MovementBinding::bound(Control::Shoot, button::SHOOT),
    MovementBinding::bound(Control::AimUp, button::AIM_UP),
    MovementBinding::bound(Control::AimDown, button::AIM_DOWN),
];

impl ControllerSample {
    pub fn movement_actions(&self, bindings: &ControlBindings) -> Result<MovementActions, Control> {
        MOVEMENT_BINDINGS.iter().try_fold(
            MovementActions {
                held: Buttons::default(),
                pressed: Buttons::default(),
            },
            |actions, row| row.translate(actions, self, bindings),
        )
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
pub struct DrawnControls {
    pub sample: ControllerSample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShootActions {
    pub current: MovementActions,
    pub previous_pressed: Buttons,
}

impl DrawnControls {
    pub const fn draw(&mut self, sample: ControllerSample) {
        self.sample = sample;
    }

    pub fn shoot_actions(
        &self,
        current: &ControllerSample,
        bindings: &ControlBindings,
    ) -> Result<ShootActions, Control> {
        let actions = current.movement_actions(bindings)?;
        let shoot = bound_button(bindings, Control::Shoot)?;
        Ok(ShootActions {
            current: actions,
            previous_pressed: if self.sample.pressed.contains(shoot) {
                button::SHOOT
            } else {
                Buttons::default()
            },
        })
    }
}
