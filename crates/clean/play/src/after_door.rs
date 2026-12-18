use rooms::doors::{Activity, Doors, Report};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActorsAfterDoor {
    Opportunity,
    Held,
}

#[must_use]
pub fn actors_after_door_report(carried: &Doors, report: &Report) -> ActorsAfterDoor {
    if carried.brightening() || !report.runs[Activity::Enemies] {
        ActorsAfterDoor::Held
    } else {
        ActorsAfterDoor::Opportunity
    }
}
