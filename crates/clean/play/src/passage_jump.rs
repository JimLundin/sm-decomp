use player::{State, controls::ControllerSample};
use rooms::doors::{Activity, Doors, Report};
use serde::Deserialize;
use session::modes::WorkStart;
use sound::EffectOffer;
use types::save_files::{Control, ControlBindings};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum JumpHistoryVisit {
    Offered,
    Held,
}

impl JumpHistoryVisit {
    pub fn draw_controls(
        self,
        player: &mut State,
        sample: ControllerSample,
        bindings: &ControlBindings,
    ) -> Result<(), Control> {
        match self {
            Self::Offered => player.passage_controls(sample, bindings),
            Self::Held => Ok(()),
        }
    }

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
    if work.has_begun() {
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
