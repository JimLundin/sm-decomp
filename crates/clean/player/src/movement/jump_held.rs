use crate::movement::rows::{AnimationHandover, Met};
use crate::movement::rules::MovementRules;
use crate::movement::tick::MovementFrame;
use crate::pose::{Action, Pose};
use core::num::Wrapping;
use types::Buttons;
use types::button::JUMP;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FrameBefore {
    LandedOrEnded,
    Other,
}

types::stored_choice!(FrameBefore, false => Other, true => LandedOrEnded);

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct JumpHeld {
    pub frames: Wrapping<u16>,
    pub before: FrameBefore,
}

impl JumpHeld {
    pub const NONE: Self = Self {
        frames: Wrapping(0),
        before: FrameBefore::Other,
    };

    fn presses(self, r: &MovementRules) -> bool {
        self.before == FrameBefore::LandedOrEnded && counts(self.frames, r)
    }

    pub(crate) fn pressed(self, pressed: Buttons, r: &MovementRules) -> Buttons {
        if self.presses(r) {
            Buttons(pressed.0 | JUMP.0)
        } else {
            pressed
        }
    }

    pub(crate) fn then(
        self,
        t: &crate::movement::tick::MovementTurn<impl types::World>,
        previous: JumpButton,
        before: FrameBefore,
    ) -> Self {
        let held = if self.presses(t.rules) {
            Wrapping(0)
        } else {
            self.frames
        };
        Self {
            frames: counted_on(held, previous, JumpButton::of(t.frame.pad)),
            before,
        }
    }
}

fn counted_on(frames: Wrapping<u16>, previous: JumpButton, now: JumpButton) -> Wrapping<u16> {
    if previous == JumpButton::Held && now == JumpButton::Held {
        frames + Wrapping(1)
    } else {
        Wrapping(0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum JumpButton {
    Held,
    Up,
}

types::stored_choice!(JumpButton, false => Up, true => Held);

impl JumpButton {
    #[must_use]
    pub const fn of(pad: Buttons) -> Self {
        if pad.any(JUMP) { Self::Held } else { Self::Up }
    }

    pub(crate) const fn previous_draw(f: &MovementFrame) -> Self {
        if f.pressed.any(JUMP) {
            Self::Up
        } else {
            Self::of(f.pad)
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub struct DrawnJumpHistory {
    pub jump_held: JumpHeld,
    pub last_draw: JumpButton,
}

impl DrawnJumpHistory {
    pub fn draw(&mut self, jump: JumpButton) {
        self.jump_held.frames = counted_on(self.jump_held.frames, self.last_draw, jump);
        self.last_draw = jump;
    }
}

fn counts(frames: Wrapping<u16>, r: &MovementRules) -> bool {
    r.held_through.contains(&frames.0) || r.held_long.contains(&frames.0)
}

impl FrameBefore {
    pub(crate) fn left_behind(
        met: Option<Met>,
        handed_over: AnimationHandover,
        was: Pose,
        now: Pose,
    ) -> Self {
        let landed = met == Some(Met::Floor) && matches!(now.action, Action::Landing(_));
        let ended = handed_over == AnimationHandover::HandedOver
            && matches!(was.action, Action::Turning(_) | Action::Landing(_));
        if landed || ended {
            Self::LandedOrEnded
        } else {
            Self::Other
        }
    }
}
