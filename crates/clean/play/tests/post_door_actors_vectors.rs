#![cfg(test)]

use play::{ActorsAfterDoor, actors_after_door_report};
use rooms::doors::{Activity, Door, Doors, FadeTime, ItemVisibility, Passage, Phase, Report};
use serde::Deserialize;
use types::DoorwayId;

mod passage_vectors;
use passage_vectors::{Cases, CutCompletion};
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    post_door: Cases<Cut, Constructed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    shade: ShadeChange,
    actor_increment: u32,
    finished: CutCompletion,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    entries: NonEmpty<String>,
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

fn vectors() -> Cases<Cut, Constructed> {
    let file: VectorFile = vector_file::load("post-door-actors").expect("valid passage cases");
    file.post_door
}

fn carried(phase: CarriedPhase) -> Doors {
    let passage_phase = match phase {
        CarriedPhase::Darkening => Phase::Darkening(FadeTime::START),
        CarriedPhase::Brightening => Phase::Brightening(FadeTime::START),
    };
    Doors::Passing(Passage {
        phase: passage_phase,
        ..Passage::through(Door {
            doorway: DoorwayId(0),
            items_dark: ItemVisibility::Visible,
        })
    })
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
    for row in &vectors().constructed {
        let admitted = actors_after_door_report(&carried(row.phase), &report(row.report));
        let case = format!("{} ({:?})", row.id, row.entries);
        assert_eq!(admitted, row.after_door, "{case}");
    }
}

#[test]
fn selected_darkening_records_align_actor_and_shade_changes() {
    for row in &vectors().recorded {
        let id = row.context();
        for (number, cut) in row
            .cuts
            .iter()
            .enumerate()
            .filter(|(_, cut)| cut.actor_increment != 0)
        {
            let label = format!("{id} cut {number} ({:?})", cut.finished);
            assert_eq!(
                cut.shade,
                ShadeChange::Changed,
                "{label} actor increment must share a shade change"
            );
        }
    }
}
