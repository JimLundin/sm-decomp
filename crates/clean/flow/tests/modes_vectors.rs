#![cfg(test)]

mod intro_cut_admission;
mod mode_report;
mod opening_music;

use flow::modes::{Mode, hand_on};
use intro_cut_admission::IntroCutVector;
use mode_report::Report;
use opening_music::OpeningVector;
use serde::Deserialize;
use vector_file::NonEmpty;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModesFile {
    vector: NonEmpty<TakeVector>,
    intro_cut_vector: Vec<IntroCutVector>,
    music_cut_vector: Vec<OpeningVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    takes: NonEmpty<Take>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Next {
    Unchanged,
    #[serde(untagged)]
    Owner(Mode),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Take {
    mode: Mode,
    report: Report,
    next: Next,
}

fn modes_file() -> ModesFile {
    toml::from_str(&vector_file::read("modes").expect("the modes vectors")).expect("modes")
}

fn next_owner(mode: Mode, report: Report) -> Next {
    let Report::End(end) = report else {
        return Next::Unchanged;
    };
    let Some(next) = hand_on(mode, end, ()) else {
        return Next::Unchanged;
    };
    Next::Owner(next.owner)
}

#[test]
fn every_take_selects_the_expected_owner() {
    for vector in modes_file().vector {
        check_takes(&vector);
    }
}

#[test]
fn every_intro_cut_is_admitted_as_expected() {
    let vectors = modes_file().intro_cut_vector;
    assert_ne!(vectors.len(), 0, "the file holds Intro cut vectors");
    let failures = intro_cut_admission::failures(&vectors);
    assert_eq!(failures.len(), 0, "{}", failures.join("\n"));
}

fn check_takes(vector: &TakeVector) {
    let _ = vector
        .takes
        .iter()
        .enumerate()
        .fold(None, |owner, (at, take)| handed(vector, owner, at, take));
}

fn handed(vector: &TakeVector, carried: Option<Mode>, index: usize, take: &Take) -> Option<Mode> {
    if let Some(owner) = carried {
        assert_eq!(take.mode, owner, "{} take {index}: active owner", vector.id);
    }
    let next = next_owner(take.mode, take.report);
    assert_eq!(next, take.next, "{} take {index}: next", vector.id);
    match next {
        Next::Owner(owner) => Some(owner),
        Next::Unchanged => None,
    }
}

#[test]
fn every_opening_music_cut_preserves_work_and_music_order() {
    let vectors = modes_file().music_cut_vector;
    assert_ne!(vectors.len(), 0, "vectors must not be empty");
    for vector in vectors {
        vector.check();
    }
}
