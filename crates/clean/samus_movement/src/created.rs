//! Spec: `NewlyCreated`. A newly created Samus: another owner makes her at a place, standing
//! still, and her whole movement State comes from that place and pose alone. Spec:
//! `TheIntroStandsHerLeft`: the intro stands her still facing left, keeping the rest of her
//! State.
//!
//! Neither is a frame: she makes no move, the pad and the pose chart choose nothing, and
//! nothing a frame reports is reported. Her next frame starts from the State each leaves.

use crate::getaway::Getaway;
use crate::jump_held::{JumpButton, JumpHeld};
use crate::knockback::Knockback;
use crate::rules::Bounces;
use crate::run::{Carry, Dashing, Run};
use crate::samus::{Choices, Samus, Seat};
use crate::travel::TravelledDistances;
use crate::vertical::{Phase, Vertical};
use types::{Action, Aim, Body, Facing, Gun, Legs, Pose, Position, Side, ZERO};

/// Spec: `NewlyCreated`. Her complete movement State as she is made.
///
/// It is `Samus` herself, the previous draw's jump button (`Jumping`) and her latest
/// directional travels (`TravelledDistances`), each for the caller to hold where it holds the
/// rest of her memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NewSamus {
    /// Her State as she stands where she is made, at rest.
    pub samus: Samus,
    /// Jump as the previous draw that updated jump history sampled it: up, as she is made.
    pub last_draw: JumpButton,
    /// Her latest directional travels: all four zero, so firing before her first ordinary move
    /// hands a shot no motion.
    pub travelled: TravelledDistances,
}

/// Spec: `NewlyCreated`, its first arm: the pose she is made in, standing still, aimed forward,
/// facing `facing` (left, right or the screen). `TheIntroStandsHerLeft` stands her so, facing
/// left.
const fn standing_still(facing: Facing) -> Pose {
    Pose {
        body: Body::Upright,
        action: Action::Still,
        facing,
        aim: Aim::Forward,
        gun: Gun::Stowed,
        legs: Legs::Together,
    }
}

/// Spec: `NewlyCreated`. The knockback's side as she is made: no rule reads a side before a
/// hit gives one (`PushTime`), so the player can't tell it.
const SIDE_BEFORE_ANY_HIT: Side = Side::Left;

impl Samus {
    /// Spec: `NewlyCreated`. Samus appears at `place`, standing still, aimed forward, facing
    /// `facing` (left, right or the screen), with nothing under way and nothing remembered,
    /// whatever State she had before.
    ///
    /// Her position is the place, subpixels included. Her horizontal speed and dash are 0, she
    /// isn't dashing, her motion follows the pad and points the way she faces. Her vertical speed
    /// is 0 and she isn't falling at 0, with no bounces, and she isn't seated on a slope. Jump
    /// held through counts 0 with nothing landed or ended the frame before, and the previous
    /// draw's jump is up. The pose she is made in is her latest choice, with none before it. No
    /// push time is left and no push is under way; no flyby shove is pending or under way and
    /// no release speed is saved. Her latest directional travels are all zero.
    #[must_use]
    pub fn appears(place: Position, facing: Facing) -> NewSamus {
        let pose = standing_still(facing);
        let samus = Self {
            position: place,
            run: Run {
                speed: ZERO,
                way: Side::of(facing),
                carry: Carry::FollowsPad,
                dash: ZERO,
                dashing: Dashing::Off,
            },
            vertical: Vertical {
                speed: ZERO,
                phase: Phase::Ground,
                bounces: Bounces::None,
            },
            pose,
            choices: Choices::starting_in(pose),
            seat: Seat::Unseated,
            jump_held: JumpHeld::NONE,
            knockback: Knockback::spent(SIDE_BEFORE_ANY_HIT),
            getaway: Getaway::Idle,
            getaway_release_speed: None,
        };
        NewSamus {
            samus,
            last_draw: JumpButton::Up,
            travelled: TravelledDistances::fresh(),
        }
    }

    /// Spec: `TheIntroStandsHerLeft`. The intro stands her still, aimed forward, facing left:
    /// that pose becomes her latest choice, and her latest choice before it the one before. The
    /// rest of her State is kept: her position, her speeds and dash, whether she is dashing,
    /// falling, skidding or carrying on, her bounces, her seat, jump held through, the knockback
    /// and the flyby shove. The previous draw's jump and her travels, which the caller holds, are
    /// the caller's to keep as they are.
    pub const fn stand_still_facing_left(&mut self) {
        self.pose = standing_still(Facing::Left);
        self.choices.record(Some(self.pose));
    }
}
