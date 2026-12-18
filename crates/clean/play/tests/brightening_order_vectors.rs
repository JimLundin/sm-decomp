#![cfg(test)]

use play::{BrighteningTurn, brightening_turns};
use rooms::doors::PassageWork;
use serde::Deserialize;
use session::modes::WorkStart;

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
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "row")]
    _row: String,
    #[serde(rename = "first")]
    _first: u32,
    starts: Vec<WorkStart>,
    fade_steps: Vec<PassageWork>,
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
    start: WorkStart,
    fade_step: PassageWork,
    order: Vec<BrighteningTurn>,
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
    assert_eq!((recorded.len(), constructed.len()), (6, 4), "the two forms");
    (recorded, constructed)
}

fn turns(start: WorkStart, fade: PassageWork) -> Vec<BrighteningTurn> {
    brightening_turns(start, fade).collect()
}

#[test]
fn constructed_cuts_give_the_actors_before_the_fade() {
    let (_, constructed) = vectors();
    for row in &constructed {
        assert_eq!(turns(row.start, row.fade_step), row.order, "{}", row.id);
    }
}

#[test]
fn recorded_cuts_give_one_actor_turn_per_new_work_frame() {
    let (recorded, _) = vectors();
    for row in &recorded {
        let id = &row.id;
        let cuts = row.starts.len();
        assert_eq!(
            [
                row.fade_steps.len(),
                row.actor_increments.len(),
                row.finished.len()
            ],
            [cuts; 3],
            "{id}: aligned cuts"
        );
        for (cut, ((&start, &fade), &increment)) in row
            .starts
            .iter()
            .zip(&row.fade_steps)
            .zip(&row.actor_increments)
            .enumerate()
        {
            let turns = turns(start, fade);
            let actor_turns = turns
                .iter()
                .filter(|&&turn| turn == BrighteningTurn::Actors)
                .count();
            let observed_actor_turns = usize::from(increment > 0);
            assert_eq!(
                actor_turns, observed_actor_turns,
                "{id} cut {cut}: actor turns"
            );
            assert_eq!(
                turns.contains(&BrighteningTurn::Fade),
                fade.is_ready(),
                "{id} cut {cut}: the fade's own progress"
            );
        }
    }
}

#[test]
fn interrupted_starts_differ_from_continuation() {
    let (recorded, _) = vectors();
    let interrupted = recorded.iter().filter(|row| {
        row.starts
            .windows(2)
            .any(|pair| pair == [WorkStart::Continues, WorkStart::Began])
    });
    let mut rows = 0;
    for row in interrupted {
        rows += 1;
        for (cut, pair) in row.starts.windows(2).enumerate() {
            let later = cut + 1;
            let had_turn = row.actor_increments[later] > 0;
            let model_turn = turns(pair[1], row.fade_steps[later])[..]
                .first()
                .is_some_and(|&turn| turn == BrighteningTurn::Actors);
            assert_eq!(model_turn, had_turn, "{} cut {later}", row.id);
        }
    }
    assert_eq!(rows, 3, "the three interrupted rows");
}
