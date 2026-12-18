use player::State;
use player::movement::JumpButton;
use rooms::doors::{Activity, Doors, Report};
use session::modes::WorkStart;

/// Whether a cut gives the jump history its write while a passage holds
/// movement and pose choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpHistoryVisit {
    Offered,
    Held,
}

impl JumpHistoryVisit {
    /// Hands an offered visit's sampled jump to the player, who owns the write.
    pub fn write(self, state: &mut State, jump: JumpButton) {
        match self {
            Self::Offered => state.passage_draw(jump),
            Self::Held => {}
        }
    }
}

/// While the new room brightens, only fresh work offers the visit, whatever
/// the room drew. In any other phase the room's draw activity decides.
#[must_use]
pub fn passage_jump_history(doors: &Doors, work: WorkStart, report: &Report) -> JumpHistoryVisit {
    let offered = if doors.brightening() {
        work.began()
    } else {
        report.runs[Activity::Drawn]
    };
    if offered {
        JumpHistoryVisit::Offered
    } else {
        JumpHistoryVisit::Held
    }
}
