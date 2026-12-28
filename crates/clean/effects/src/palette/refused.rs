use render::colour_effects::{ColourEffectRef, ColourEffectsState, EffectContent, Place};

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
    if state.places.len() == usize::from(rules.places.get()) {
        match state
            .places
            .iter()
            .position(|&place| !is_valid(place, content))
        {
            Some(index) => Err(Unsupported::InvalidPlace(index.saturating_add(1))),
            None => Ok(()),
        }
    } else {
        Err(Unsupported::WrongPlaceCount(state.places.len()))
    }
}

pub(crate) fn check_requests(
    content: &EffectContent,
    requests: &[Request],
) -> Result<(), Unsupported> {
    let Some(effect) = requests
        .iter()
        .filter_map(|&request| match request {
            Request::Start(effect) | Request::ReplaceActive(effect) => Some(effect),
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
            Some(effect) if effect.is_admitted(running.cursor)
        ),
    }
}
