use render::colour_effects::{ColourEffectRef, Place, RunningEffect};
use types::program::clip;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Start(ColourEffectRef),
    StopAll,
    ReplaceActive(ColourEffectRef),
}

pub(crate) fn apply(places: &mut [Place], request: Request) {
    match request {
        Request::Start(effect) => start(places, effect),
        Request::StopAll => places.fill(Place::Free),
        Request::ReplaceActive(effect) => {
            places.fill(Place::Free);
            start(places, effect);
        }
    }
}

fn start(places: &mut [Place], effect: ColourEffectRef) {
    if let Some(free) = places.iter_mut().find(|place| matches!(place, Place::Free)) {
        *free = Place::Running(RunningEffect {
            effect,
            cursor: clip::START,
        });
    }
}
