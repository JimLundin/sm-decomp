use crate::movement::rows::{AnimationHandover, Met};
use crate::movement::rules::MovementRules;
use crate::movement::tick::MovementFrame;
use crate::pose::{Action, Pose};
use core::num::Wrapping;
use types::Buttons;
use types::bounded::add_words;
use types::button::JUMP;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum FrameBefore {
    LandedOrEnded,
    Other,
}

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

    fn counted(self, last_draw: JumpButton, jump: JumpButton) -> Self {
        Self {
            frames: counted_on(self.frames, last_draw, jump),
            ..self
        }
    }

    fn should_repeat_jump(self, r: &MovementRules) -> bool {
        self.before == FrameBefore::LandedOrEnded && is_repeat_window(self.frames, r)
    }

    pub(crate) fn pressed(self, pressed: Buttons, r: &MovementRules) -> Buttons {
        if self.should_repeat_jump(r) {
            pressed.union(JUMP)
        } else {
            pressed
        }
    }
}

fn counted_on(frames: Wrapping<u16>, previous: JumpButton, now: JumpButton) -> Wrapping<u16> {
    if previous == JumpButton::Held && now == JumpButton::Held {
        let Wrapping(word) = frames;
        Wrapping(add_words(word, 1).value.get())
    } else {
        Wrapping(0)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum JumpButton {
    Held,
    Up,
}

impl JumpButton {
    #[must_use]
    pub const fn of(pad: Buttons) -> Self {
        if pad.has_any(JUMP) {
            Self::Held
        } else {
            Self::Up
        }
    }

    pub(crate) const fn previous_draw(f: &MovementFrame) -> Self {
        if f.pressed.has_any(JUMP) {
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
    pub(super) fn played(
        self,
        pad: Buttons,
        rules: &MovementRules,
        before: FrameBefore,
    ) -> JumpHeld {
        let held = if self.jump_held.should_repeat_jump(rules) {
            Wrapping(0)
        } else {
            self.jump_held.frames
        };
        JumpHeld {
            frames: counted_on(held, self.last_draw, JumpButton::of(pad)),
            before,
        }
    }

    pub fn draw(&mut self, jump: JumpButton) {
        self.jump_held = self.jump_held.counted(self.last_draw, jump);
        self.last_draw = jump;
    }
}

fn is_repeat_window(frames: Wrapping<u16>, r: &MovementRules) -> bool {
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
