#![cfg(test)]

use player::movement::{Knockback, Samus, Vertical};
use player::pose::{Action, Pose};

struct RecoilSeed {
    phase: super::Phase,
    action: Action,
    push: Option<super::Push>,
}

fn pushed_down(phase: super::Phase, action: Action, seed: Samus) -> Samus {
    RecoilSeed {
        phase,
        action,
        push: Some(super::Push::Down),
    }
    .samus(seed)
}

impl RecoilSeed {
    fn pose(&self, pose: Pose) -> Pose {
        let Pose {
            body,
            facing,
            aim,
            gun,
            legs,
            ..
        } = pose;
        Pose {
            body,
            action: self.action,
            facing,
            aim,
            gun,
            legs,
        }
    }

    fn samus(self, seed: Samus) -> Samus {
        let Samus {
            position,
            run,
            vertical,
            pose,
            choices,
            seat,
            jump_held,
            knockback,
            getaway,
            getaway_release_speed,
            pending_proposal,
        } = seed;
        let Knockback {
            time_left, side, ..
        } = knockback;
        let Vertical { speed, bounces, .. } = vertical;
        Samus {
            position,
            run,
            vertical: Vertical {
                speed,
                phase: self.phase,
                bounces,
            },
            pose: self.pose(pose),
            choices,
            seat,
            jump_held,
            knockback: Knockback {
                time_left,
                side,
                push: self.push,
            },
            getaway,
            getaway_release_speed,
            pending_proposal,
        }
    }
}

#[test]
fn push_exit_in_air_requires_the_preceding_rise_and_no_floor_stop() {
    use super::{Phase, Push, RunAfterPush, phase_after_push};

    let seed = super::movement::seed(&Vec::from_iter(std::iter::repeat_n(0, 0x10000))).unwrap();
    let before = RecoilSeed {
        phase: Phase::Rising,
        action: Action::Recoiling,
        push: Some(Push::Down),
    }
    .samus(seed);
    let after = RecoilSeed {
        phase: Phase::GroundFalling,
        action: Action::Recoiling,
        push: None,
    }
    .samus(seed);

    assert_eq!(
        phase_after_push(&before, &after, RunAfterPush::Unstopped),
        Phase::Falling
    );
    assert_eq!(
        phase_after_push(&before, &after, RunAfterPush::Stopped),
        Phase::GroundFalling
    );
    let grounded = pushed_down(Phase::Ground, Action::Recoiling, seed);
    assert_eq!(
        phase_after_push(&grounded, &after, RunAfterPush::Unstopped),
        Phase::GroundFalling
    );
}

#[test]
fn grounded_leap_keeps_its_footing_until_the_first_leap_move() {
    use super::{Phase, Push, RunAfterPush, phase_after_push};

    let seed = super::movement::seed(&Vec::from_iter(std::iter::repeat_n(0, 0x10000))).unwrap();
    let before = RecoilSeed {
        phase: Phase::Ground,
        action: Action::Recoiling,
        push: Some(Push::Down),
    }
    .samus(seed);
    let after = RecoilSeed {
        phase: Phase::Moonfall,
        action: Action::Leaping,
        push: Some(Push::Down),
    }
    .samus(seed);

    assert_eq!(
        phase_after_push(&before, &after, RunAfterPush::Unstopped),
        Phase::Ground
    );
    let rising = pushed_down(Phase::Rising, Action::Recoiling, seed);
    assert_eq!(
        phase_after_push(&rising, &after, RunAfterPush::Unstopped),
        Phase::Moonfall
    );
    assert_eq!(
        phase_after_push(&rising, &after, RunAfterPush::Stopped),
        Phase::Ground
    );
    let leaping = pushed_down(Phase::Rising, Action::Leaping, seed);
    assert_eq!(
        phase_after_push(&leaping, &after, RunAfterPush::Unstopped),
        Phase::Moonfall
    );
}

#[test]
fn samus_way_is_compared_only_while_she_carries_on() {
    use player::movement::{Carry, Dashing, Run};
    use types::{Side, ZERO};
    let run = |way, carry| {
        super::run(&Run {
            speed: ZERO,
            way,
            carry,
            dash: ZERO,
            dashing: Dashing::Off,
        })
        .unwrap()
    };
    assert_eq!(
        run(Side::Left, Carry::FollowsPad),
        run(Side::Right, Carry::FollowsPad)
    );
    assert_ne!(
        run(Side::Left, Carry::CarriesOn),
        run(Side::Right, Carry::CarriesOn)
    );
}
