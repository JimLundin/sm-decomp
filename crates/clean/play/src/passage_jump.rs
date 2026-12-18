use rooms::doors::{Activity, Doors, Report};
use session::modes::WorkStart;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum JumpHistoryVisit {
    Offered,
    Held,
}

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
