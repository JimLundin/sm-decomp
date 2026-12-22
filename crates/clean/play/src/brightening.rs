use rooms::doors::PassageWork;
use session::modes::WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, types::serde::Deserialize)]
#[serde(crate = "types::serde")]
pub enum BrighteningTurn {
    Actors,
    Fade,
}

pub fn admitted_brightening_turns(
    work: WorkStart,
    fade: PassageWork,
) -> impl Iterator<Item = BrighteningTurn> {
    let actors = if work.began() {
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
