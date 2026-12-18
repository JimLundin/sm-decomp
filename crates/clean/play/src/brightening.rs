use rooms::doors::PassageWork;
use session::modes::WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrighteningTurn {
    Actors,
    Fade,
}

pub fn admitted_brightening_turns(
    work: WorkStart,
    fade: PassageWork,
) -> impl Iterator<Item = BrighteningTurn> {
    let actors = work.began().then_some(BrighteningTurn::Actors);
    let fade = fade.is_ready().then_some(BrighteningTurn::Fade);
    actors.into_iter().chain(fade)
}
