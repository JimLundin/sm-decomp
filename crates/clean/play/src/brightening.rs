use rooms::doors::PassageWork;
use session::modes::WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum BrighteningTurn {
    Actors,
    Fade,
}

pub const BRIGHTENING_ORDER: [BrighteningTurn; 2] =
    [BrighteningTurn::Actors, BrighteningTurn::Fade];

impl BrighteningTurn {
    const fn is_offered(self, work: WorkStart, fade: PassageWork) -> bool {
        match self {
            Self::Actors => work.began(),
            Self::Fade => fade.is_ready(),
        }
    }
}

pub fn brightening_turns(
    work: WorkStart,
    fade: PassageWork,
) -> impl Iterator<Item = BrighteningTurn> {
    BRIGHTENING_ORDER
        .into_iter()
        .filter(move |turn| turn.is_offered(work, fade))
}
