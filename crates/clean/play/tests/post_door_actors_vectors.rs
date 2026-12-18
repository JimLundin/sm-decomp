#![cfg(test)]

use play::{ActorsAfterDoor, actors_after_door_report};
use rooms::doors::{Activity, Door, Doors, FadeTime, ItemVisibility, Passage, Phase, Report};
use serde::Deserialize;
use types::DoorwayId;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    post_door: Vec<PostDoorVector>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum PostDoorVector {
    Recorded(Recorded),
    Constructed(Constructed),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recorded {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: String,
    #[serde(rename = "first")]
    _first: u32,
    shade_changes: Vec<bool>,
    actor_increments: Vec<u32>,
    finished: Vec<bool>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    phase: CarriedPhase,
    report: ReportedActors,
    after_door: ExpectedActors,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(from = "bool")]
struct ExpectedActors(ActorsAfterDoor);

impl From<bool> for ExpectedActors {
    fn from(after_door: bool) -> Self {
        Self(if after_door {
            ActorsAfterDoor::Opportunity
        } else {
            ActorsAfterDoor::Held
        })
    }
}

#[derive(Clone, Copy, Deserialize)]
enum CarriedPhase {
    Darkening,
    Brightening,
}

#[derive(Clone, Copy, Deserialize)]
enum ReportedActors {
    Admits,
    Holds,
}

fn vectors() -> (Vec<Recorded>, Vec<Constructed>) {
    let text = vector_file::read("post-door-actors").expect("expected the post-door vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    let mut recorded = Vec::new();
    let mut constructed = Vec::new();
    for vector in file.post_door {
        match vector {
            PostDoorVector::Recorded(row) => recorded.push(row),
            PostDoorVector::Constructed(row) => constructed.push(row),
        }
    }
    (recorded, constructed)
}

fn carried(phase: CarriedPhase) -> Doors {
    let mut passage = Passage::through(Door {
        doorway: DoorwayId(0),
        items_dark: ItemVisibility::Visible,
    });
    passage.phase = match phase {
        CarriedPhase::Darkening => Phase::Darkening(FadeTime::START),
        CarriedPhase::Brightening => Phase::Brightening(FadeTime::START),
    };
    Doors::Passing(passage)
}

fn report(actors: ReportedActors) -> Report {
    let mut report = Report::play();
    report.runs[Activity::Drawn] = true;
    report.runs[Activity::Enemies] = matches!(actors, ReportedActors::Admits);
    report
}

#[test]
fn the_carried_phase_and_the_door_report_admit_the_after_door_actors() {
    let (_, constructed) = vectors();
    for row in &constructed {
        let admitted = actors_after_door_report(&carried(row.phase), &report(row.report));
        assert_eq!(admitted, row.after_door.0, "{}", row.id);
    }
}

#[test]
fn selected_darkening_records_align_actor_and_shade_changes() {
    let (recorded, _) = vectors();
    for row in &recorded {
        let id = &row.id;
        let cuts = row.shade_changes.len();
        assert_eq!(
            [row.actor_increments.len(), row.finished.len()],
            [cuts; 2],
            "{id}: aligned cuts"
        );
        let observed = row.shade_changes.iter().zip(&row.actor_increments);
        for (cut, (&shade_changed, &increment)) in observed.enumerate() {
            assert!(
                increment == 0 || shade_changed,
                "{id} cut {cut}: the actor increment shares the shade-change cut"
            );
        }
    }
}
