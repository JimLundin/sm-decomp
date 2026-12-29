#![cfg(test)]

use core::num::Wrapping;
use play::{
    ContactGeometry, PadHold, RoomLock, RoomPlayerAdmission, RunningCut, ScheduledTurn, passage_pad,
};
use rooms::doors::{Activity, Report};
use serde::Deserialize;
use std::sync::mpsc::{Sender, channel};
use types::{Pair, Position};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    admission: Vec<AdmissionVector>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum AdmissionVector {
    Start(StartVector),
    Passage(PassageVector),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    lock: RoomLock,
    pad: PadHold,
    player: Admission,
    contact: ContactGeometry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    projectiles: Admission,
    pad_visit: PadVisit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum PadVisit {
    Visited,
    Carried,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Admitted,
    Held,
}

const POPULATION: &str = "the existing population";
const ORDINARY: &str = "the ordinary player";

fn vectors() -> Vec<AdmissionVector> {
    let text = vector_file::read("room-player-admission")
        .expect("expected the room player admission vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    assert_eq!(file.admission.len(), 5, "every admission vector");
    file.admission
}

fn start() -> Position {
    Pair {
        x: types::fixed(Wrapping(0x40), 0x1234),
        y: types::fixed(Wrapping(0x80), 0x5678),
    }
}

fn admission_of<T>(turn: &ScheduledTurn<T>) -> Admission {
    match turn {
        ScheduledTurn::Admitted(_) => Admission::Admitted,
        ScheduledTurn::Held => Admission::Held,
    }
}

#[derive(Debug)]
enum Built {
    Ordinary,
}

fn ordinary_player(built: &Sender<Built>) -> &str {
    built
        .send(Built::Ordinary)
        .expect("expected the row runner to count the player builds");
    ORDINARY
}

fn check_start(row: &StartVector) {
    let id = &row.id;
    let (built, builds) = channel();
    let admission = RoomPlayerAdmission {
        lock: row.lock,
        pad: row.pad,
    };
    let RunningCut {
        population,
        player,
        start: given_start,
        contact_geometry,
    } = admission.running_cut(
        ScheduledTurn::Admitted(POPULATION),
        || ordinary_player(&built),
        start(),
    );
    assert_eq!(
        population,
        ScheduledTurn::Admitted(POPULATION),
        "{id}: the population keeps its visit"
    );
    assert_eq!(admission_of(&player), row.player, "{id}: player turn");
    if let ScheduledTurn::Admitted(turn) = player {
        assert_eq!(turn, ORDINARY, "{id}: the ordinary player is admitted");
    }
    let expected_builds = match row.player {
        Admission::Admitted => 1,
        Admission::Held => 0,
    };
    let built_players = builds.try_iter().count();
    assert_eq!(
        built_players, expected_builds,
        "{id}: player adapter builds"
    );
    assert_eq!(given_start, start(), "{id}: start position");
    assert_eq!(contact_geometry, row.contact, "{id}: contact geometry");
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Cover {
    byte: u8,
}

struct PadVisitor {
    id: String,
    carried: Cover,
    visited: Cover,
    visits: Sender<Cover>,
}

impl PadVisitor {
    fn visit(&self, prior: Cover) -> Cover {
        let id = &self.id;
        assert_eq!(
            prior, self.carried,
            "{id}: the pad visit reads the carried value"
        );
        self.visits
            .send(prior)
            .expect("expected the row runner to count the pad visits");
        self.visited
    }
}

fn check_passage(row: &PassageVector) {
    let id = &row.id;
    let mut report = Report::play();
    if row.projectiles == Admission::Admitted {
        report.runs.insert(Activity::Projectiles);
    } else {
        report.runs.remove(Activity::Projectiles);
    }
    let (visit, visits_seen) = channel();
    let carried = Cover { byte: 0x12 };
    let visited = Cover { byte: 0x34 };
    let pad = PadVisitor {
        id: id.clone(),
        carried,
        visited,
        visits: visit,
    };
    let returned = passage_pad(&report, carried, |prior| pad.visit(prior));
    let visits = visits_seen.try_iter().count();
    let expected_visits = match row.pad_visit {
        PadVisit::Visited => 1,
        PadVisit::Carried => 0,
    };
    let expected = match row.pad_visit {
        PadVisit::Visited => visited,
        PadVisit::Carried => carried,
    };
    assert_eq!(visits, expected_visits, "{id}: pad visits");
    assert_eq!(returned, expected, "{id}: pad and cover");
}

#[test]
fn each_vector_admits_the_room_owners_it_records() {
    for row in vectors() {
        match row {
            AdmissionVector::Start(start) => check_start(&start),
            AdmissionVector::Passage(passage) => check_passage(&passage),
        }
    }
}
