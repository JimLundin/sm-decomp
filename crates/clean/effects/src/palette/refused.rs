use render::colour_effects::{
    ColourEffect, ColourEffectRef, ColourEffectsState, EffectContent, Place, RunningEffect,
};

use crate::palette::requests::Request;
use crate::palette::rules::Rules;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    UnknownEffect(ColourEffectRef),
    WrongPlaceCount(usize),
    InvalidPlace(usize),
}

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

fn is_valid(place: Place, content: &EffectContent) -> bool {
    match place {
        Place::Free => true,
        Place::Running(running) => content
            .get(&running.effect)
            .is_some_and(|effect| progress_fits(running, effect)),
    }
}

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
