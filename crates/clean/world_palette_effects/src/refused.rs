//! Cuts the colour effects can't play (Spec: `RefusedInput`).

use types::colour_effects::{
    ColourEffect, ColourEffectRef, ColourEffectsState, EffectContent, Place, RunningEffect,
};

use crate::requests::Request;
use crate::rules::Rules;

/// Spec: `RefusedInput`. Why a cut was refused whole, before anything changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    /// A start names an effect the content doesn't hold.
    UnknownEffect(ColourEffectRef),
    /// The State holds this many places, not the rules' `places`.
    WrongPlaceCount(usize),
    /// The place, numbered from 1, holds a running effect the spec doesn't admit: an effect
    /// the content doesn't hold, more samples shown than it has, or frames left that its
    /// samples shown don't allow.
    InvalidPlace(usize),
}

/// Spec: `RefusedInput`. Whether the State is one the spec admits for this content and these
/// rules: exactly `places` places, each free or running an effect whose progress fits it.
///
/// # Errors
///
/// `WrongPlaceCount` when the State holds more places or fewer than the rules' `places`,
/// `InvalidPlace` for the first place whose running effect is not valid.
pub fn check_state(
    state: &ColourEffectsState,
    content: &EffectContent,
    rules: Rules,
) -> Result<(), Unsupported> {
    if state.places.len() != usize::from(rules.places.get()) {
        return Err(Unsupported::WrongPlaceCount(state.places.len()));
    }
    state
        .places
        .iter()
        .position(|place| !is_valid(*place, content))
        .map_or(Ok(()), |index| {
            Err(Unsupported::InvalidPlace(index.saturating_add(1)))
        })
}

/// Refuses requests that start an unknown effect, wherever that start comes among them.
pub fn check_requests(content: &EffectContent, requests: &[Request]) -> Result<(), Unsupported> {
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
fn is_valid(place: Place, content: &EffectContent) -> bool {
    match place {
        Place::Free => true,
        Place::Running(running) => content
            .get(&running.effect)
            .is_some_and(|effect| progress_fits(running, effect)),
    }
}

/// Samples shown at most the effect's number of samples; frames left 0 before the first sample
/// shows, and otherwise below the duration of the sample it last showed.
fn progress_fits(running: RunningEffect, effect: &ColourEffect) -> bool {
    running
        .samples_shown
        .checked_sub(1)
        .map_or(running.frames_left == 0, |before_last| {
            effect
                .sample_after(before_last)
                .is_some_and(|last| running.frames_left < last.duration().get())
        })
}
