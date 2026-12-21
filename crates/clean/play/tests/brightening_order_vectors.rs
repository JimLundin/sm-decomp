#![cfg(test)]

use play::{BrighteningTurn, admitted_brightening_turns};
use rooms::doors::PassageWork;
use serde::Deserialize;
use session::modes::WorkStart;

mod passage_vectors;
use passage_vectors::{CutCompletion, vector_context};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    brightening: Vec<BrighteningVector>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum BrighteningVector {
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
    starts: Vec<WorkStart>,
    fade_steps: Vec<PassageWork>,
    actor_increments: Vec<u32>,
    #[serde(rename = "finished")]
    _finished: Vec<CutCompletion>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Constructed {
    id: String,
    entries: Vec<String>,
    source: String,
    start: WorkStart,
    fade_step: PassageWork,
    order: Vec<String>,
}

fn vectors() -> (Vec<Recorded>, Vec<Constructed>) {
    let text = vector_file::read("brightening-order").expect("expected the brightening vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    let mut recorded = Vec::new();
    let mut constructed = Vec::new();
    for vector in file.brightening {
        match vector {
            BrighteningVector::Recorded(row) => recorded.push(row),
            BrighteningVector::Constructed(row) => constructed.push(row),
        }
    }
    (recorded, constructed)
}

fn turn_named(name: &str) -> BrighteningTurn {
    match name {
        "Actors" => BrighteningTurn::Actors,
        "Fade" => BrighteningTurn::Fade,
        other => panic!("unknown brightening turn {other}"),
    }
}

fn admitted(start: WorkStart, fade: PassageWork) -> Vec<BrighteningTurn> {
    admitted_brightening_turns(start, fade).collect()
}

#[test]
fn each_work_and_fade_combination_admits_its_turns_in_order() {
    let (_, constructed) = vectors();
    for row in &constructed {
        let order: Vec<_> = row.order.iter().map(|name| turn_named(name)).collect();
        let case = vector_context(&row.id, &row.source, &row.entries);
        assert_eq!(admitted(row.start, row.fade_step), order, "{case}");
    }
}

#[test]
fn each_recorded_cut_admits_actors_first_on_new_work_and_the_fade_on_passage_work() {
    let (recorded, _) = vectors();
    for row in &recorded {
        let id = vector_context(&row.id, &row.source, &row.entries);
        let cuts = row.starts.len();
        assert_eq!(
            [row.fade_steps.len(), row.actor_increments.len()],
            [cuts; 2],
            "{id} has aligned cuts in {} from frame {}",
            row.row,
            row.first
        );
        let observed = row
            .starts
            .iter()
            .zip(&row.fade_steps)
            .zip(&row.actor_increments);
        for (cut, ((&start, &fade), &increment)) in observed.enumerate() {
            let turns = admitted(start, fade);
            assert_eq!(
                turns.first() == Some(&BrighteningTurn::Actors),
                increment > 0,
                "{id} cut {cut}: the actors run on the first admitted turn"
            );
            assert_eq!(
                turns.contains(&BrighteningTurn::Fade),
                fade.is_ready(),
                "{id} cut {cut}: Rooms steps on its PassageWork"
            );
        }
    }
}
