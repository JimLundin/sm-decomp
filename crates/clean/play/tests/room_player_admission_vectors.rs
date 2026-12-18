#![cfg(test)]

use core::cell::Cell;
use core::num::Wrapping;
use play::{
    ContactGeometry, PadHold, RoomLock, RoomPlayerAdmission, RunningCut, ScheduledTurn, passage_pad,
};
use rooms::doors::{Activity, Report};
use serde::Deserialize;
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
    lock: LockRow,
    pad: PadRow,
    player: Admission,
    contact: ContactRow,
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
#[serde(from = "bool")]
enum PadVisit {
    Visited,
    Carried,
}

impl From<bool> for PadVisit {
    fn from(visited: bool) -> Self {
        if visited {
            Self::Visited
        } else {
            Self::Carried
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum LockRow {
    Open,
    Locked,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum PadRow {
    Released,
    Holding,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum ContactRow {
    Available,
    Withheld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Admission {
    Admitted,
    Held,
}

impl From<LockRow> for RoomLock {
    fn from(row: LockRow) -> Self {
        Self::from(matches!(row, LockRow::Locked))
    }
}

impl From<PadRow> for PadHold {
    fn from(row: PadRow) -> Self {
        Self::from(matches!(row, PadRow::Holding))
    }
}

impl From<ContactRow> for ContactGeometry {
    fn from(row: ContactRow) -> Self {
        Self::from(matches!(row, ContactRow::Available))
    }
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

fn check_start(row: &StartVector) {
    let id = &row.id;
    let built = Cell::new(0_u8);
    let admission = RoomPlayerAdmission {
        lock: row.lock.into(),
        pad: row.pad.into(),
    };
    let RunningCut {
        population,
        player,
        start: given_start,
        contact_geometry,
    } = admission.running_cut(
        ScheduledTurn::Admitted(POPULATION),
        || {
            built.set(built.get().wrapping_add(1));
            ORDINARY
        },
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
    assert_eq!(built.get(), expected_builds, "{id}: player adapter builds");
    assert_eq!(given_start, start(), "{id}: start position");
    assert_eq!(
        contact_geometry,
        ContactGeometry::from(row.contact),
        "{id}: contact geometry"
    );
}

fn check_passage(row: &PassageVector) {
    let id = &row.id;
    let mut report = Report::play();
    report.runs[Activity::Projectiles] = row.projectiles == Admission::Admitted;
    let visits = Cell::new(0_u8);
    let carried = (0x12_u8, "the carried cover");
    let visited = (0x34_u8, "the visited cover");
    let returned = passage_pad(&report, carried, |prior| {
        assert_eq!(
            prior, carried,
            "{id}: the pad visit reads the carried value"
        );
        visits.set(visits.get().wrapping_add(1));
        visited
    });
    let (expected_visits, expected) = match row.pad_visit {
        PadVisit::Visited => (1, visited),
        PadVisit::Carried => (0, carried),
    };
    assert_eq!(visits.get(), expected_visits, "{id}: pad visits");
    assert_eq!(returned, expected, "{id}: pad and cover");
}

#[test]
fn each_vector_admits_the_room_owners_it_records() {
    for row in vectors() {
        match row {
            AdmissionVector::Start(row) => check_start(&row),
            AdmissionVector::Passage(row) => check_passage(&row),
        }
    }
}
