use rooms::doors::{Activity, Doors, Report};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum ActorsAfterDoor {
    Opportunity,
    Held,
}

#[must_use]
pub fn actors_after_door(before_door: &Doors, report: &Report) -> ActorsAfterDoor {
    if before_door.is_brightening() || !report.runs.contains(Activity::Enemies) {
        ActorsAfterDoor::Held
    } else {
        ActorsAfterDoor::Opportunity
    }
}
