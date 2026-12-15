use types::Parts;

use crate::appearance::clip::{Clip, Frames, Step};
use crate::appearance::inputs::{Inputs, MoveEvent};
use crate::appearance::rules::AppearanceRules;
use crate::appearance::state::Playhead;

#[must_use]
pub fn recoil_restart(inputs: &Inputs, clip_after: &Clip) -> Playhead {
    Playhead::on(
        Step::FIRST,
        clip_after.hold(Step::FIRST),
        &[inputs.liquid.start_slowdown],
    )
}

#[must_use]
pub fn standing_restart(playhead: Playhead, inputs: &Inputs, rules: &AppearanceRules) -> Playhead {
    if !inputs.moves[MoveEvent::StandingRestart] {
        return playhead;
    }
    Playhead {
        step: Step::FIRST,
        time_left: rules.restart_frames.before_the_run_down(),
    }
}

#[must_use]
pub fn wall_jump_ready(playhead: Playhead, inputs: &Inputs, clip: &Clip) -> Playhead {
    let before_kick = clip.kick.and_then(Step::before);
    match before_kick {
        Some(step) if inputs.moves[MoveEvent::WallJumpReadied] => Playhead {
            step,
            time_left: Frames::LAST,
        },
        Some(_) | None => playhead,
    }
}

#[must_use]
pub fn fast_fall(
    playhead: Playhead,
    inputs: &Inputs,
    clip: &Clip,
    rules: &AppearanceRules,
) -> Playhead {
    let ahead = clip.fast_fall.filter(|&step| playhead.step < step);
    match ahead {
        Some(step) if inputs.vertical_speed.size() >= rules.fast_fall_speed => Playhead {
            step,
            time_left: rules.fast_fall_frames.before_the_run_down(),
        },
        Some(_) | None => playhead,
    }
}

#[must_use]
pub fn rising_hold(
    playhead: Playhead,
    inputs: &Inputs,
    clip: &Clip,
    rules: &AppearanceRules,
) -> Playhead {
    let holds = inputs.heading_down != crate::appearance::DrawVerticalHeading::Down
        && clip.rising == Some(playhead.step)
        && playhead.time_left == Frames::LAST;
    if !holds {
        return playhead;
    }
    Playhead {
        time_left: rules.rising_frames.before_the_run_down(),
        ..playhead
    }
}
