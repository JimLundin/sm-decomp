//! Requests to start an effect or stop them all (Spec: `EffectStarts`).

use types::colour_effects::{Place, RunningEffect};
use types::zebes::ColourEffectRef;

use crate::rules::Rules;

/// What another part of the game asks of the colour effects on a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Start this effect in the first free place.
    Start(ColourEffectRef),
    /// Stop every running effect, leaving the colours they wrote.
    StopAll,
}

/// Applies one request to the places the one before it left.
pub fn apply(places: &mut Vec<Place>, request: Request, rules: Rules) {
    match request {
        Request::Start(effect) => start(places, effect, rules),
        Request::StopAll => places.clear(),
    }
}

/// Spec: `EffectStarts`. The effect runs in the free place that advances first, with no sample
/// shown and no frame held, so the next advance shows its first sample. With every one of the
/// `places` places running, the start is dropped.
fn start(places: &mut Vec<Place>, effect: ColourEffectRef, rules: Rules) {
    let started = Place::Running(RunningEffect {
        effect,
        samples_shown: 0,
        frames_held: 0,
    });
    let usable = usize::from(rules.places.get());
    if let Some(free) = places
        .iter_mut()
        .take(usable)
        .find(|place| matches!(place, Place::Free))
    {
        *free = started;
    } else if places.len() < usable {
        places.push(started);
    }
}
