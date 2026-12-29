use crate::appearance::clip::{BoostStage, Clip, Frames};
use crate::equipment::Spin;
use crate::pose::Action;
use sound::{CueId, EffectOffer};

use crate::appearance::inputs::{Activity, ButtonHold, Charge, Figure, Inputs};
use crate::appearance::progress::ClipProgress;
use crate::appearance::state::Animation;

enum StartPolicy {
    EveryEntry,
    FreshSpin,
    FreshOutsideCinematics,
}

struct SpinRule {
    cue: CueId,
    start: StartPolicy,
}

const fn spin_rule(spin: Spin) -> SpinRule {
    match spin {
        Spin::Plain => SpinRule {
            cue: CueId::PlainSpin,
            start: StartPolicy::FreshOutsideCinematics,
        },
        Spin::SpaceJump => SpinRule {
            cue: CueId::SpaceJump,
            start: StartPolicy::EveryEntry,
        },
        Spin::ScrewAttack => SpinRule {
            cue: CueId::ScrewAttack,
            start: StartPolicy::FreshSpin,
        },
    }
}

pub(crate) const fn spin_cue(spin: Spin) -> CueId {
    spin_rule(spin).cue
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct GraphicalContact {
    pub figure: Figure,
    pub progress: ClipProgress,
}

pub(crate) struct FootContact {
    pub(crate) contact: Option<GraphicalContact>,
    pub(crate) footstep: Option<EffectOffer>,
}

#[must_use]
pub(crate) fn foot_contact(at_start: Animation, inputs: &Inputs, clip: &Clip) -> FootContact {
    let figure = inputs.figure;
    let progress = at_start.progress;
    let contact = if figure.pose.action == Action::Running
        && progress.time_left() == Frames::LAST
        && clip.marks.contacts.contains(&progress.step())
        && clip.hold(progress.step()).is_some()
    {
        Some(GraphicalContact { figure, progress })
    } else {
        None
    };
    let quiet = at_start.stage == BoostStage::Boosting || !inputs.activities.is_empty();
    let sound = if contact.is_some() && !quiet {
        Some(EffectOffer::usual(CueId::Footstep))
    } else {
        None
    };
    FootContact {
        contact,
        footstep: sound,
    }
}

#[must_use]
pub(crate) fn spin_start(inputs: &Inputs) -> Option<EffectOffer> {
    let from = inputs.figure;
    let takes = inputs.figure_after;
    if from == takes
        || takes.pose.action != Action::Spinning
        || inputs.liquid.submerged == super::inputs::Submersion::Submerged
    {
        None
    } else {
        let rule = spin_rule(inputs.items.spin());
        if !matches!(rule.start, StartPolicy::EveryEntry) && from.pose.action.is_spin()
            || matches!(rule.start, StartPolicy::FreshOutsideCinematics)
                && inputs.activities.contains(Activity::Cinematic)
        {
            None
        } else {
            Some(EffectOffer::usual(rule.cue))
        }
    }
}

#[must_use]
pub const fn at_the_door(
    figure_after: Figure,
    shoot_held: ButtonHold,
    charge: Charge,
) -> Option<EffectOffer> {
    if figure_after.pose.action.is_spin() {
        Some(EffectOffer::usual(CueId::SpinEnded))
    } else {
        release_silence(shoot_held, charge)
    }
}

const fn release_silence(shoot_held: ButtonHold, charge: Charge) -> Option<EffectOffer> {
    if matches!(shoot_held, ButtonHold::Released) && charge.frames() < Charge::QUIET_BELOW {
        Some(EffectOffer::usual(CueId::SamusSilence))
    } else {
        None
    }
}

#[must_use]
pub const fn spin_end(kept: Action, current: Action) -> Option<EffectOffer> {
    if kept.is_spin() && !current.is_spin() {
        Some(EffectOffer::usual(CueId::SpinEnded))
    } else {
        None
    }
}
