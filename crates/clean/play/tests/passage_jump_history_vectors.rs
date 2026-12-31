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
    controls_visit: Vec<ControlsVisit>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VisitVector {
    id: String,
    entries: Vec<String>,
    phase: PhaseKind,
    work_start: Option<WorkStart>,
    reported_draw: Option<RoomDraw>,
    visit: JumpHistoryVisit,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum PhaseKind {
    Brightening,
    OtherPassage,
}

#[derive(Clone, Copy, Debug, Deserialize)]
enum RoomDraw {
    Drawn,
    Held,
}

fn vectors() -> VectorFile {
    let text = vector_file::read("passage-jump-history")
        .expect("expected the passage jump history vectors");
    let file: VectorFile = toml::from_str(&text).expect("expected the vectors to parse");
    assert_eq!(file.visit.len(), 9, "every visit vector");
    file
}

fn passing(phase: Phase) -> Doors {
    Doors::Passing(Passage {
        phase,
        ..Passage::through(Door {
            doorway: DoorwayId(0),
            items_dark: ItemVisibility::Visible,
        })
    })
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
    Report {
        runs: match draw {
            RoomDraw::Drawn => set_of([Activity::Drawn, Activity::Enemies]),
            RoomDraw::Held => set_of([Activity::Enemies]),
        },
        ..Report::play()
    }
}

fn either<T>(given: Option<T>, both: [T; 2]) -> Vec<T> {
    match (given, both) {
        (Some(value), _) => Vec::from([value]),
        (None, combined) => combined.into(),
    }
}

struct JumpRoute {
    work: WorkStart,
    draw: RoomDraw,
}

struct Case {
    doors: Doors,
    work: WorkStart,
    draw: RoomDraw,
}

fn cases(row: &VisitVector) -> Vec<Case> {
    assert_ne!(row.entries.len(), 0, "{}: cites no entry", row.id);
    let starts = either(row.work_start, [WorkStart::Began, WorkStart::Continues]);
    let draws = either(row.reported_draw, [RoomDraw::Drawn, RoomDraw::Held]);
    let inputs = Vec::from_iter(
        starts
            .iter()
            .flat_map(|&work| draws.iter().map(move |&draw| JumpRoute { work, draw })),
    );
    cuts_in(row.phase)
        .into_iter()
        .flat_map(|doors| cases_through(&doors, &inputs))
        .collect()
}

fn cases_through(doors: &Doors, inputs: &[JumpRoute]) -> Vec<Case> {
    Vec::from_iter(inputs.iter().map(|route| Case {
        doors: doors.clone(),
        work: route.work,
        draw: route.draw,
    }))
}

fn assert_visit_offer(row: &VisitVector) {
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
    for row in vectors().visit {
        assert_visit_offer(&row);
    }
}

use core::num::Wrapping;
use player::controls::ControllerSample;
use player::movement::{FrameBefore, JumpButton, JumpHeld};
use types::save_files::{Binding, Control, ControlBindings, default_controls};
use types::{ControllerButton, Facing, Pair, Set, WholeEnergy, ZERO};

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum VectorSource {
    Constructed,
    Recorded,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ControlsVisit {
    id: String,
    entries: Vec<String>,
    #[serde(rename = "source")]
    _source: VectorSource,
    phase: ControlsPhase,
    work_start: Option<WorkStart>,
    reported_draw: Option<RoomDraw>,
    visit: JumpHistoryVisit,
    before: History,
    jump: ControllerButton,
    held: Vec<ControllerButton>,
    fresh: Vec<ControllerButton>,
    after: History,
}

#[derive(Deserialize)]
enum ControlsPhase {
    Brightening,
    Quieting,
    Darkening,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct History {
    jump_count: u16,
    held: Vec<ControllerButton>,
    fresh: Vec<ControllerButton>,
}

fn sample(held: &[ControllerButton], fresh: &[ControllerButton]) -> ControllerSample {
    ControllerSample {
        held: Set::from_fn(|button| held.contains(&button)),
        pressed: Set::from_fn(|button| fresh.contains(&button)),
    }
}

impl ControlsVisit {
    fn phase(&self) -> Phase {
        match self.phase {
            ControlsPhase::Brightening => Phase::Brightening(FadeTime::START),
            ControlsPhase::Quieting => Phase::Quieting {
                asked: SilenceRequest::Asked,
            },
            ControlsPhase::Darkening => Phase::Darkening(FadeTime::START),
        }
    }

    fn routes(&self) -> Vec<JumpRoute> {
        match (&self.phase, self.work_start, self.reported_draw) {
            (ControlsPhase::Brightening, Some(work), None) => {
                // Game owns picture publication. Brightening uses the work grant with either draw report.
                [RoomDraw::Held, RoomDraw::Drawn]
                    .map(|draw| JumpRoute { work, draw })
                    .into()
            }
            (ControlsPhase::Quieting | ControlsPhase::Darkening, None, Some(draw)) => {
                // The classifier reads only the draw report in these phases.
                Vec::from([JumpRoute {
                    work: WorkStart::Continues,
                    draw,
                }])
            }
            _ => panic!(
                "{}: brightening requires only work_start, quieting and darkening require only reported_draw",
                self.id
            ),
        }
    }

    fn entering(&self) -> player::State {
        let created = player::State::appears(
            Pair { x: ZERO, y: ZERO },
            Facing::Right,
            WholeEnergy::new(99).unwrap(),
        );
        let last_draw_jump = if self.before.held.contains(&self.jump) {
            JumpButton::Held
        } else {
            JumpButton::Up
        };
        player::State {
            movement: player::movement::Samus {
                jump_held: JumpHeld {
                    frames: Wrapping(self.before.jump_count),
                    before: FrameBefore::Settled,
                },
                ..created.movement
            },
            drawn_controls: player::controls::DrawnControls {
                sample: sample(&self.before.held, &self.before.fresh),
            },
            last_draw_jump,
            ..created
        }
    }

    fn check_draw(
        &self,
        visit: JumpHistoryVisit,
        earlier: player::State,
        bindings: &ControlBindings,
    ) {
        let id = &self.id;
        let physical = sample(&self.held, &self.fresh);
        let mut state = earlier;
        assert_eq!(visit, self.visit, "{id}");
        visit.draw_controls(&mut state, physical, bindings).unwrap();
        let expected_jump = if self.visit == JumpHistoryVisit::Held {
            earlier.last_draw_jump
        } else if self.held.contains(&self.jump) {
            JumpButton::Held
        } else {
            JumpButton::Up
        };
        assert_eq!(
            state.drawn_controls.sample,
            sample(&self.after.held, &self.after.fresh),
            "{id}"
        );
        assert_eq!(
            state.movement.jump_held,
            JumpHeld {
                frames: Wrapping(self.after.jump_count),
                before: earlier.movement.jump_held.before,
            },
            "{id}"
        );
        assert_eq!(state.last_draw_jump, expected_jump, "{id}");
        assert_eq!(state.movement.pose, earlier.movement.pose, "{id}");
    }

    fn check(&self) {
        assert_eq!(self.entries, ["PassageJumpHistory"], "{}", self.id);
        let defaults = default_controls();
        let bindings = ControlBindings::from_fn(|control| match control {
            Control::Jump => Binding::Button(self.jump),
            Control::Shoot
            | Control::Run
            | Control::ItemCancel
            | Control::ItemSelect
            | Control::AimUp
            | Control::AimDown => defaults[control],
        });
        let earlier = self.entering();
        let doors = passing(self.phase());
        for JumpRoute { work, draw } in self.routes() {
            let visit = passage_jump_history(&doors, work, &report(draw));
            self.check_draw(visit, earlier, &bindings);
        }
    }
}

#[test]
fn passage_controls_vectors() {
    let rows = vectors().controls_visit;
    assert_eq!(rows.len(), 4);
    for row in rows {
        row.check();
    }
}
