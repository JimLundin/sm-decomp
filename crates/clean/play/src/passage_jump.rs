use player::State;
use rooms::doors::{Activity, Doors, Report};
use session::modes::WorkStart;
use sound::EffectOffer;

#[derive(Clone, Copy, Debug, PartialEq, Eq, types::serde::Deserialize)]
#[serde(crate = "types::serde")]
pub enum JumpHistoryVisit {
    Offered,
    Held,
}

impl JumpHistoryVisit {
    #[must_use]
    pub const fn drawing_sound(self, player: &State) -> Option<EffectOffer> {
        match self {
            Self::Offered => player.drawing_sound(),
            Self::Held => None,
        }
    }
}

#[must_use]
pub fn passage_jump_history(doors: &Doors, work: WorkStart, report: &Report) -> JumpHistoryVisit {
    let offered = if doors.is_brightening() {
        work.began()
    } else {
        report.runs.contains(Activity::Drawn)
    };
    if offered {
        JumpHistoryVisit::Offered
    } else {
        JumpHistoryVisit::Held
    }
}
