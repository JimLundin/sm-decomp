use rooms::doors::{Activity, Doors, Report};

#[derive(Clone, Copy, Debug, PartialEq, Eq, types::serde::Deserialize)]
#[serde(crate = "types::serde")]
pub enum ActorsAfterDoor {
    Opportunity,
    Held,
}

#[must_use]
pub fn actors_after_door_report(before_door: &Doors, report: &Report) -> ActorsAfterDoor {
    if before_door.is_brightening() || !report.runs.contains(Activity::Enemies) {
        ActorsAfterDoor::Held
    } else {
        ActorsAfterDoor::Opportunity
    }
}
