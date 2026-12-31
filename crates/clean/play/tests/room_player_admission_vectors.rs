#![cfg(test)]

use core::convert::Infallible;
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
    weapon_opportunity: Vec<WeaponStep>,
    weapon_work_sequence: Vec<WeaponSequence>,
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
    entries: Vec<String>,
    lock: RoomLock,
    pad: PadHold,
    player: Admission,
    contact: ContactGeometry,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PassageVector {
    id: String,
    entries: Vec<String>,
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

fn file() -> VectorFile {
    let text = vector_file::read("room-player-admission")
        .expect("expected the room player admission vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    assert_eq!(file.admission.len(), 5, "every admission vector");
    file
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
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
    let id = &row.id;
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
        |_, _| Ok::<Position, Infallible>(start()),
        start(),
    );
    assert_eq!(
        population,
        ScheduledTurn::Admitted(POPULATION),
        "{id}: the population keeps its visit"
    );
    assert_eq!(admission_of(&player), row.player, "{id}: player turn");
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
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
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
    for row in file().admission {
        match row {
            AdmissionVector::Start(start) => check_start(&start),
            AdmissionVector::Passage(passage) => check_passage(&passage),
        }
    }
}

use play::{RoomTurn, WeaponOffer, WeaponRefusal, WeaponWork};
use projectiles::CannonClock;
use session::modes::WorkStart;
use types::Facing;
use types::weapons::UpdateMode;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponSequence {
    id: String,
    entries: Vec<String>,
    source: String,
    steps: Vec<WeaponStep>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WeaponStep {
    id: Option<String>,
    entries: Option<Vec<String>>,
    source: Option<String>,
    lock: RoomLock,
    pad_hold: PadHold,
    screen_facing: Facing,
    work: Work,
    stopped: CannonClock,
    mode: OptionMode,
    offered_clock: OptionClock,
    refusal: Refusal,
}

#[derive(Deserialize)]
enum Work {
    Absent,
    Preparation,
    PlayBegan,
    PlayContinues,
    LivePassage,
}

impl Work {
    fn request(&self) -> WeaponWork {
        match self {
            Self::Absent => RoomTurn::Passage.weapon_work(WorkStart::Began),
            Self::Preparation => RoomTurn::Preparation.weapon_work(WorkStart::Began),
            Self::PlayBegan => RoomTurn::Play.weapon_work(WorkStart::Began),
            Self::PlayContinues => RoomTurn::Play.weapon_work(WorkStart::Continues),
            Self::LivePassage => WeaponWork::LivePassage,
        }
    }
}

#[derive(Deserialize)]
enum OptionMode {
    None,
    WithCannon,
    ShotsOnly,
}

#[derive(Deserialize)]
enum OptionClock {
    None,
    Running,
    Stopped,
}

#[derive(Deserialize)]
enum Refusal {
    None,
    #[serde(rename = "PadAndLock")]
    LockedPad,
    LivePassage,
}

impl WeaponStep {
    fn check(&self, id: &str) {
        let admission = RoomPlayerAdmission {
            lock: self.lock,
            pad: self.pad_hold,
        };
        let actual =
            admission.weapon_opportunity(self.work.request(), self.screen_facing, self.stopped);
        let expected_mode = match self.mode {
            OptionMode::None => None,
            OptionMode::WithCannon => Some(UpdateMode::WithCannon),
            OptionMode::ShotsOnly => Some(UpdateMode::ShotsOnly),
        };
        let clock = match self.offered_clock {
            OptionClock::None => None,
            OptionClock::Running => Some(CannonClock::Running),
            OptionClock::Stopped => Some(CannonClock::Stopped),
        };
        let offer = match expected_mode {
            Some(mode) => Some(WeaponOffer {
                mode,
                clock: clock.expect(id),
            }),
            None => {
                assert_eq!(clock, None, "{id}");
                None
            }
        };
        let expected = match self.refusal {
            Refusal::None => Ok(offer),
            Refusal::LockedPad => Err(WeaponRefusal::LockedPad),
            Refusal::LivePassage => Err(WeaponRefusal::LivePassage),
        };
        assert_eq!(actual, expected, "{id}");
    }
}

#[test]
fn weapon_opportunity_vectors() {
    let vectors = file();
    assert_eq!(vectors.weapon_opportunity.len(), 11);
    assert_eq!(vectors.weapon_work_sequence.len(), 1);
    for row in vectors.weapon_opportunity {
        assert_eq!(row.entries.as_deref().unwrap(), ["WeaponOpportunity"]);
        assert_eq!(row.source.as_deref(), Some("constructed"));
        row.check(row.id.as_deref().unwrap());
    }
    for row in vectors.weapon_work_sequence {
        assert_eq!(row.entries, ["WeaponOpportunity"]);
        assert_eq!(row.source, "constructed");
        assert_eq!(row.steps.len(), 3);
        for step in row.steps {
            assert_eq!(step.id, None, "{}", row.id);
            assert_eq!(step.entries, None, "{}", row.id);
            assert_eq!(step.source, None, "{}", row.id);
            step.check(&row.id);
        }
    }
}
