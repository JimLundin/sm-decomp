//! Requests to start an effect or stop them all (Spec: `EffectStarts`).

use types::colour_effects::{ColourEffectRef, Place, RunningEffect};

/// What another part of the game asks of the colour effects on a cut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    /// Start this effect in the first free place.
    Start(ColourEffectRef),
    /// Stop every running effect, leaving the colours they wrote.
    StopAll,
}

/// Applies one request to the places the one before it left.
pub fn apply(places: &mut [Place], request: Request) {
    match request {
        Request::Start(effect) => start(places, effect),
        Request::StopAll => places.fill(Place::Free),
    }
}

/// Spec: `EffectStarts`. The effect runs in the free place that advances first, with no sample
/// shown and no frame left, so the next advance shows its first sample. With every place
/// running, the start is dropped.
fn start(places: &mut [Place], effect: ColourEffectRef) {
    if let Some(free) = places.iter_mut().find(|place| **place == Place::Free) {
        *free = Place::Running(RunningEffect {
            effect,
            samples_shown: 0,
            frames_left: 0,
        });
    }
}
