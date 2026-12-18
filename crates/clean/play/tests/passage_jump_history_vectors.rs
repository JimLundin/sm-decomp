#![cfg(test)]

use play::{JumpHistoryVisit, passage_jump_history};
use rooms::doors::{
    Activity, Door, Doors, FadeTime, ItemVisibility, Passage, Phase, Report, SilenceRequest,
};
use serde::Deserialize;
use session::modes::WorkStart;
use types::{DoorwayId, set_of};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    visit: Vec<VisitVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisitVector {
    id: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    #[serde(rename = "source")]
    _source: String,
    phase: PhaseKind,
    work_start: Option<WorkStart>,
    reported_draw: Option<RoomDraw>,
    #[serde(deserialize_with = "visit")]
    visit: JumpHistoryVisit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum PhaseKind {
    Brightening,
    OtherPassage,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(from = "bool")]
enum RoomDraw {
    Drawn,
    Held,
}

impl From<bool> for RoomDraw {
    fn from(drawn: bool) -> Self {
        if drawn { Self::Drawn } else { Self::Held }
    }
}

fn visit<'de, D: serde::Deserializer<'de>>(wire: D) -> Result<JumpHistoryVisit, D::Error> {
    bool::deserialize(wire).map(|offered| {
        if offered {
            JumpHistoryVisit::Offered
        } else {
            JumpHistoryVisit::Held
        }
    })
}

fn vectors() -> Vec<VisitVector> {
    let text = vector_file::read("passage-jump-history")
        .expect("expected the passage jump history vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    assert_eq!(file.visit.len(), 9, "every visit vector");
    file.visit
}

fn passing(phase: Phase) -> Doors {
    let mut passage = Passage::through(Door {
        doorway: DoorwayId(0),
        items_dark: ItemVisibility::Visible,
    });
    passage.phase = phase;
    Doors::Passing(passage)
}

fn cuts_in(kind: PhaseKind) -> Vec<Doors> {
    match kind {
        PhaseKind::Brightening => [FadeTime::START, FadeTime(7)]
            .map(|t| passing(Phase::Brightening(t)))
            .into(),
        PhaseKind::OtherPassage => [
            Phase::Quieting {
                asked: SilenceRequest::Asked,
            },
            Phase::Darkening(FadeTime::START),
            Phase::Darkening(FadeTime(7)),
            Phase::Squaring,
            Phase::BUILDING,
            Phase::CONTENTS_WORK,
        ]
        .map(passing)
        .into(),
    }
}

fn report(draw: RoomDraw) -> Report {
    let mut report = Report::play();
    report.runs = match draw {
        RoomDraw::Drawn => set_of([Activity::Drawn, Activity::Enemies]),
        RoomDraw::Held => set_of([Activity::Enemies]),
    };
    report
}

fn either<T: Copy>(given: Option<T>, both: [T; 2]) -> Vec<T> {
    match (given, both) {
        (Some(value), _) => Vec::from([value]),
        (None, both) => both.into(),
    }
}

struct Case {
    doors: Doors,
    work: WorkStart,
    draw: RoomDraw,
}

fn cases(row: &VisitVector) -> Vec<Case> {
    let starts = either(row.work_start, [WorkStart::Began, WorkStart::Continues]);
    let draws = either(row.reported_draw, [RoomDraw::Drawn, RoomDraw::Held]);
    let inputs: Vec<_> = starts
        .iter()
        .flat_map(|&work| draws.iter().map(move |&draw| (work, draw)))
        .collect();
    cuts_in(row.phase)
        .into_iter()
        .flat_map(|doors| {
            inputs.iter().map(move |&(work, draw)| Case {
                doors: doors.clone(),
                work,
                draw,
            })
        })
        .collect()
}

fn assert_row_offers_its_visit(row: &VisitVector) {
    let id = &row.id;
    for Case { doors, work, draw } in cases(row) {
        assert_eq!(
            passage_jump_history(&doors, work, &report(draw)),
            row.visit,
            "{id}: {doors:?}, {work:?}, {draw:?}"
        );
    }
}

#[test]
fn each_cut_offers_the_history_visit_the_vector_records() {
    for row in vectors() {
        assert_row_offers_its_visit(&row);
    }
}
