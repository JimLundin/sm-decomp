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
    let Some(index) = state
        .places
        .iter()
        .position(|place| !is_valid(*place, content))
    else {
        return Ok(());
    };
    Err(Unsupported::InvalidPlace(index.saturating_add(1)))
}

pub fn check_requests(content: &EffectContent, requests: &[Request]) -> Result<(), Unsupported> {
    let Some(effect) = requests
        .iter()
        .filter_map(|request| match request {
            Request::Start(effect) | Request::ReplaceActive(effect) => Some(*effect),
            Request::StopAll => None,
        })
        .find(|effect| !content.contains_key(effect))
    else {
        return Ok(());
    };
    Err(Unsupported::UnknownEffect(effect))
}

fn is_valid(place: Place, content: &EffectContent) -> bool {
    match place {
        Place::Free => true,
        Place::Running(running) => matches!(
            content.get(&running.effect),
            Some(effect) if progress_fits(running, effect)
        ),
    }
}

fn progress_fits(running: RunningEffect, effect: &ColourEffect) -> bool {
    let Some(before_last) = running.samples_shown.checked_sub(1) else {
        return running.frames_left == 0;
    };
    matches!(
        effect.sample_after(before_last),
        Some(last) if running.frames_left < last.duration().get()
    )
}
