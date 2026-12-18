#![cfg(test)]

mod mode_report;

use flow::modes::{Mode, hand_on};
use mode_report::Report;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ModesFile {
    vector: Vec<TakeVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TakeVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    takes: Vec<Take>,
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
    match hand_on(mode, end, ()) {
        Some(next) => Next::Owner(next.owner),
        None => Next::Unchanged,
    }
}

#[test]
fn every_take_selects_the_expected_owner() {
    for vector in modes_file().vector {
        check_takes(&vector);
    }
}

fn check_takes(vector: &TakeVector) {
    let mut carried = None;
    for (index, take) in vector.takes.iter().enumerate() {
        if let Some(owner) = carried {
            assert_eq!(take.mode, owner, "{} take {index}: active owner", vector.id);
        }
        let next = next_owner(take.mode, take.report);
        assert_eq!(next, take.next, "{} take {index}: next", vector.id);
        carried = match next {
            Next::Owner(owner) => Some(owner),
            Next::Unchanged => None,
        };
    }
}
