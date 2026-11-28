//! Cuts the colour effects can't play (Spec: `RefusedInput`).

use types::colour_effects::{
    ColourEffect, ColourEffectsState, EffectContent, Place, RunningEffect,
};
use types::zebes::ColourEffectRef;

use crate::requests::Request;

/// Spec: `RefusedInput`. Why a cut was refused whole, before anything changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    /// A start names an effect the content doesn't hold.
    UnknownEffect(ColourEffectRef),
    /// The place, numbered from 1, holds a running effect the spec doesn't admit: an effect
    /// the content doesn't hold, more samples shown than it has, or frames held that its
    /// samples shown don't allow.
    InvalidPlace(usize),
}

/// Refuses a cut whose State is not valid, or whose requests start an unknown effect,
/// wherever that start comes among them.
pub fn check_cut(
    state: &ColourEffectsState,
    content: &EffectContent,
    requests: &[Request],
) -> Result<(), Unsupported> {
    if let Some(index) = state
        .places
        .iter()
        .position(|place| !is_valid(place, content))
    {
        return Err(Unsupported::InvalidPlace(index.saturating_add(1)));
    }
    let unknown = requests
        .iter()
        .filter_map(|request| match request {
            Request::Start(effect) => Some(*effect),
            Request::StopAll => None,
        })
        .find(|effect| !content.contains_key(effect));
    unknown.map_or(Ok(()), |effect| Err(Unsupported::UnknownEffect(effect)))
}

/// A free place is valid; a running one is valid when the content holds its effect and its
/// progress fits that effect.
fn is_valid(place: &Place, content: &EffectContent) -> bool {
    match place {
        Place::Free => true,
        Place::Running(running) => content
            .get(&running.effect)
            .is_some_and(|effect| progress_fits(running, effect)),
    }
}

/// Samples shown at most the effect's number of samples; frames held 0 before the first sample
/// shows, and otherwise below the duration of the sample it last showed.
fn progress_fits(running: &RunningEffect, effect: &ColourEffect) -> bool {
    running
        .samples_shown
        .checked_sub(1)
        .map_or(running.frames_held == 0, |last| {
            effect
                .samples
                .get(last)
                .is_some_and(|sample| running.frames_held < sample.duration.frames())
        })
}
