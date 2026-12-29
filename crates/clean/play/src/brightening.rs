use core::iter::Chain;
use core::option;
use rooms::doors::PassageWork;
use serde::Deserialize;
use session::modes::WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum BrighteningTurn {
    Actors,
    Fade,
}

pub fn admitted_brightening_turns(
    work: WorkStart,
    fade: PassageWork,
) -> Chain<option::IntoIter<BrighteningTurn>, option::IntoIter<BrighteningTurn>> {
    let actors = if work.has_begun() {
        Some(BrighteningTurn::Actors)
    } else {
        None
    };
    let next_fade = if fade.is_ready() {
        Some(BrighteningTurn::Fade)
    } else {
        None
    };
    actors.into_iter().chain(next_fade)
}
