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
    if doors.is_brightening() {
        brightening_visit(work)
    } else {
        reported_visit(report)
    }
}

const fn brightening_visit(work: WorkStart) -> JumpHistoryVisit {
    if work.began() {
        JumpHistoryVisit::Offered
    } else {
        JumpHistoryVisit::Held
    }
}

fn reported_visit(report: &Report) -> JumpHistoryVisit {
    if report.runs.contains(Activity::Drawn) {
        JumpHistoryVisit::Offered
    } else {
        JumpHistoryVisit::Held
    }
}
