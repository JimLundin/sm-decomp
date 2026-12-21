#![cfg(test)]

use play::{ActorsAfterDoor, actors_after_door_report};
use rooms::doors::{Activity, Door, Doors, FadeTime, ItemVisibility, Passage, Phase, Report};
use serde::Deserialize;
use types::DoorwayId;

mod passage_vectors;
use passage_vectors::{CutCompletion, vector_context};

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
    entries: Vec<String>,
    source: String,
    row: String,
    first: u32,
    shade_changes: Vec<ShadeChange>,
    actor_increments: Vec<u32>,
    finished: Vec<CutCompletion>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    entries: Vec<String>,
    source: String,
    phase: CarriedPhase,
    report: ReportedActors,
    after_door: ActorsAfterDoor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum ShadeChange {
    Held,
    Changed,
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
    report.runs.insert(Activity::Drawn);
    if matches!(actors, ReportedActors::Admits) {
        report.runs.insert(Activity::Enemies);
    } else {
        report.runs.remove(Activity::Enemies);
    }
    report
}

#[test]
fn the_carried_phase_and_the_door_report_admit_the_after_door_actors() {
    let (_, constructed) = vectors();
    for row in &constructed {
        let admitted = actors_after_door_report(&carried(row.phase), &report(row.report));
        let case = vector_context(&row.id, &row.source, &row.entries);
        assert_eq!(admitted, row.after_door, "{case}");
    }
}

#[test]
fn selected_darkening_records_align_actor_and_shade_changes() {
    let (recorded, _) = vectors();
    for row in &recorded {
        let id = vector_context(&row.id, &row.source, &row.entries);
        let cuts = row.shade_changes.len();
        assert_eq!(
            [row.actor_increments.len(), row.finished.len()],
            [cuts; 2],
            "{id} has aligned cuts in {} from frame {}",
            row.row,
            row.first
        );
        let observed = row.shade_changes.iter().zip(&row.actor_increments);
        for (cut, (&shade_changed, &increment)) in observed.enumerate() {
            assert!(
                increment == 0 || shade_changed == ShadeChange::Changed,
                "{id} cut {cut}: the actor increment shares the shade-change cut"
            );
        }
    }
}
