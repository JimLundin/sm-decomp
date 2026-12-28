#![cfg(test)]

use play::{BrighteningTurn, admitted_brightening_turns};
use rooms::doors::PassageWork;
use serde::Deserialize;
use session::modes::WorkStart;

mod passage_vectors;
use passage_vectors::{Cases, CutCompletion};
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    brightening: Cases<Cut, Constructed>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Cut {
    start: WorkStart,
    fade: PassageWork,
    actor_increment: u32,
    finished: CutCompletion,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    entries: NonEmpty<String>,
    start: WorkStart,
    fade_step: PassageWork,
    order: Vec<BrighteningTurn>,
}

fn vectors() -> Cases<Cut, Constructed> {
    let file: VectorFile = vector_file::load("brightening-order").expect("valid passage cases");
    file.brightening
}

fn admitted(start: WorkStart, fade: PassageWork) -> Vec<BrighteningTurn> {
    admitted_brightening_turns(start, fade).collect()
}

#[test]
fn each_work_and_fade_combination_admits_its_turns_in_order() {
    for row in &vectors().constructed {
        let case = format!("{} ({:?})", row.id, row.entries);
        assert_eq!(admitted(row.start, row.fade_step), row.order, "{case}");
    }
}

#[test]
fn each_recorded_cut_admits_actors_first_on_new_work_and_the_fade_on_passage_work() {
    for row in &vectors().recorded {
        let id = row.context();
        for (number, cut) in row.cuts.iter().enumerate() {
            let label = format!("{id} cut {number} ({:?})", cut.finished);
            let turns = admitted(cut.start, cut.fade);
            assert_eq!(
                turns.first() == Some(&BrighteningTurn::Actors),
                cut.actor_increment > 0,
                "{label} actor opportunity"
            );
            assert_eq!(
                turns.contains(&BrighteningTurn::Fade),
                cut.fade.is_ready(),
                "{label} fade opportunity"
            );
        }
    }
}

#[test]
fn a_case_can_expect_no_turns_but_neither_group_nor_cuts_can_be_empty() {
    let recording = r#"[[brightening]]
source = "recorded"
id = "record"
entries = ["BrighteningActorTurn"]
row = "test"
first = 1
cuts = [{ start = "Continues", fade = "Pending", actor_increment = 0, finished = "Finished" }]
"#;
    let example = r#"[[brightening]]
source = "constructed"
id = "continued"
entries = ["BrighteningActorTurn"]
start = "Continues"
fade_step = "Pending"
order = []
"#;
    let valid = format!("{recording}{example}");
    let file: VectorFile = toml::from_str(&valid).unwrap();
    assert_eq!(file.brightening.constructed.first().order, []);
    for malformed in ["brightening = []", recording, example] {
        assert_ne!(toml::from_str::<VectorFile>(malformed).err(), None);
    }
    let empty = format!(
        "{}cuts = []\n{example}",
        recording.split_once("cuts =").unwrap().0
    );
    assert_ne!(toml::from_str::<VectorFile>(&empty).err(), None);
    let missing = valid.replace("actor_increment = 0, ", "");
    assert_ne!(toml::from_str::<VectorFile>(&missing).err(), None);
}
