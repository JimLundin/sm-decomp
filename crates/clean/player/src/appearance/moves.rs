use types::Parts;

use crate::appearance::clip::{Clip, Frames, Step};
use crate::appearance::inputs::{Inputs, MoveEvent};
use crate::appearance::progress::ClipProgress;
use crate::appearance::rules::AppearanceRules;

#[must_use]
pub(crate) fn recoil_restart(inputs: &Inputs, clip_after: &Clip) -> ClipProgress {
    ClipProgress::on(
        Step::FIRST,
        clip_after.hold(Step::FIRST),
        &[inputs.liquid.start_slowdown],
    )
}

#[must_use]
pub(crate) fn standing_restart(
    progress: ClipProgress,
    inputs: &Inputs,
    rules: &AppearanceRules,
) -> ClipProgress {
    if inputs.moves.contains(MoveEvent::StandingRestart) {
        ClipProgress::new(Step::FIRST, rules.restart_frames.before_the_run_down())
    } else {
        progress
    }
}

#[must_use]
pub(crate) fn wall_jump_ready(
    progress: ClipProgress,
    inputs: &Inputs,
    clip: &Clip,
) -> ClipProgress {
    let before_kick = clip.marks.kick.and_then(Step::before);
    match before_kick {
        Some(step) if inputs.moves.contains(MoveEvent::WallJumpReadied) => {
            ClipProgress::new(step, Frames::LAST)
        }
        Some(_) | None => progress,
    }
}

#[must_use]
pub(crate) fn fast_fall(
    progress: ClipProgress,
    inputs: &Inputs,
    clip: &Clip,
    rules: &AppearanceRules,
) -> ClipProgress {
    let ahead = clip.marks.fast_fall.filter(|&step| progress.step() < step);
    match ahead {
        Some(step) if inputs.vertical_speed.size() >= rules.fast_fall_speed => {
            ClipProgress::new(step, rules.fast_fall_frames.before_the_run_down())
        }
        Some(_) | None => progress,
    }
}

#[must_use]
pub(crate) fn rising_hold(
    progress: ClipProgress,
    inputs: &Inputs,
    clip: &Clip,
    rules: &AppearanceRules,
) -> ClipProgress {
    let holds = inputs.heading_down != super::inputs::DrawVerticalHeading::Down
        && clip.marks.rising == Some(progress.step())
        && progress.time_left() == Frames::LAST;
    if holds {
        ClipProgress::new(progress.step(), rules.rising_frames.before_the_run_down())
    } else {
        progress
    }
}
