use super::AppearanceVectors;
use super::Presence;
use player::appearance::{
    Appearance, AppearanceProgram, AppearanceRules, Clip, ClipMarks, ClipProgress, Control, Dash,
    DashReport, ElevatorReach, FramePart, Frames, MoveEvent, StandingClip, StandingPlacement, Step,
};
use serde::Deserialize;
use sound::CueId;
use types::program::{self, Program};
use types::{Side, set_of};

use super::{Library, VectorInputs, asked, frame, hold, play, read_file, slowdown, untouched};

fn held_clip(frames: u8) -> Clip {
    Clip::new(
        Program(Vec::from([
            AppearanceProgram::show(hold(frames), None),
            program::Step::Family(Control::Again(Step::FIRST)),
        ])),
        ClipMarks::default(),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoilState {
    step: u8,
    left: u8,
    kept: player::pose::Action,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RecoilVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    figure: player::appearance::Figure,
    figure_after: player::appearance::Figure,
    before: RecoilState,
    hold: u8,
    start_slowdown: u8,
    after: RecoilState,
    spin_ends: Presence,
}

impl RecoilVector {
    fn given(&self) -> VectorInputs {
        VectorInputs {
            pose: super::StartingFigure {
                figure: self.figure,
            },
            pose_after: Some(self.figure_after),
            start_slowdown: self.start_slowdown,
            prepared: super::Preparation::Prepared,
            ..VectorInputs::default()
        }
    }

    fn run(&self, library: &Library) {
        let given = self.given();
        let mut frame = frame(&given, set_of([FramePart::Movement, FramePart::Drawing]));
        frame.inputs.moves.insert(MoveEvent::ForcedRecoil);
        let clip = held_clip(self.hold);
        let content = library.content(Vec::from([
            super::clip_for(frame.inputs.figure, &clip),
            super::clip_for(frame.inputs.figure_after, &clip),
        ]));
        let state = |recoil: &RecoilState| Appearance {
            kept_action: recoil.kept,
            ..appearance_with_progress(
                untouched(),
                ClipProgress::new(Step(recoil.step), Frames(recoil.left)),
            )
        };
        let player::appearance::AppearanceUpdate { after, outputs } = play(
            state(&self.before),
            &frame,
            &content,
            &AppearanceRules::VANILLA,
        );
        let Self { id, source, .. } = self;
        assert_eq!(after, state(&self.after), "{id} ({source}): her State");
        assert_eq!(
            if asked(&outputs) == [CueId::SpinEnded] {
                Presence::Present
            } else {
                Presence::Absent
            },
            self.spin_ends,
            "{id} ({source}): the spin's end"
        );
    }
}

const fn appearance_with_progress(state: Appearance, progress: ClipProgress) -> Appearance {
    Appearance {
        animation: state.animation.with_progress(progress),
        ..state
    }
}

#[test]
fn recoil_restart_vectors() {
    let AppearanceVectors { file, library } = read_file();
    for vector in &file.recoil_restart {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        vector.run(&library);
    }
    assert_ne!(
        file.recoil_restart.len(),
        0,
        "file.recoil_restart must not be empty"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Playing {
    step: u8,
    left: u8,
}

impl Playing {
    fn progress(&self) -> ClipProgress {
        ClipProgress::new(Step(self.step), Frames(self.left))
    }
}

#[derive(Deserialize)]
enum ReachClip {
    Starts,
    Keeps,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Reach {
    side: Side,
    clip: ReachClip,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ReachVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    figure: player::appearance::Figure,
    before: Playing,
    reach: Option<Reach>,
    hold: u8,
    #[serde(default)]
    start_slowdown: u8,
    figure_after: player::appearance::Figure,
    after: Playing,
}

#[test]
fn elevator_reach_vectors() {
    let AppearanceVectors { file, library } = read_file();
    for vector in &file.elevator_reach {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let reach = vector.reach.as_ref().map(|reach| ElevatorReach {
            side: reach.side,
            clip: match reach.clip {
                ReachClip::Starts => StandingClip::Starts {
                    start_slowdown: slowdown(vector.start_slowdown),
                },
                ReachClip::Keeps => StandingClip::Keeps,
            },
        });
        let standing = held_clip(vector.hold);
        let clips = reach
            .map(|extension| super::clip_for(extension.figure(), &standing))
            .into_iter()
            .collect();
        let content = library.content(clips);
        let before = appearance_with_progress(untouched(), vector.before.progress());
        let mut state = before;
        let drawn = state
            .reach_elevator(reach, vector.figure, &content.view())
            .expect("expected the standing clip");
        let ReachVector { id, source, .. } = vector;
        assert_eq!(drawn, vector.figure_after, "{id} ({source}): her figure");
        assert_eq!(
            state,
            appearance_with_progress(before, vector.after.progress()),
            "{id} ({source}): her State"
        );
    }
    assert_ne!(
        file.elevator_reach.len(),
        0,
        "file.elevator_reach must not be empty"
    );
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Placement {
    RoomStart,
    Handoff,
    None,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlacementVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    placement: Placement,
    placed: Option<player::appearance::Figure>,
    figure: player::appearance::Figure,
    remembered: player::appearance::Figure,
    before: Playing,
    hold: u8,
    #[serde(default)]
    start_slowdown: u8,
    after: Playing,
}

impl PlacementVector {
    fn placement(&self) -> Option<StandingPlacement> {
        assert_ne!(self.entries.len(), 0, "{}: cites no entry", self.id);
        let placed = self.placed;
        match self.placement {
            Placement::None => {
                assert_eq!(placed, None, "{}: expected no placed pose", self.id);
                None
            }
            Placement::RoomStart | Placement::Handoff => {
                assert_ne!(placed, None, "{}: expected a placed pose", self.id);
                placed.map(|position| StandingPlacement {
                    figure: position,
                    remembered: self.remembered.pose,
                    start_slowdown: slowdown(self.start_slowdown),
                })
            }
        }
    }

    fn run(&self, library: &Library) {
        let placement = self.placement();
        let standing = held_clip(self.hold);
        let clips = placement
            .map(|placed_figure| super::clip_for(placed_figure.figure, &standing))
            .into_iter()
            .collect();
        let content = library.content(clips);
        let before = appearance_with_progress(untouched(), self.before.progress());
        let mut state = before;
        let was = self.figure;
        let drawn = state
            .place_standing(placement, was, &content.view())
            .expect("expected the placed pose's clip");
        let Self { id, source, .. } = self;
        assert_eq!(
            drawn,
            match placement {
                Some(StandingPlacement { figure, .. }) => figure,
                None => was,
            },
            "{id} ({source}): her figure"
        );
        assert_eq!(
            state,
            appearance_with_progress(before, self.after.progress()),
            "{id} ({source}): her State"
        );
    }
}

#[test]
fn intro_placement_vectors() {
    let AppearanceVectors { file, library } = read_file();
    assert_ne!(
        file.intro_placement.len(),
        0,
        "expected intro placements in the file"
    );
    for vector in &file.intro_placement {
        vector.run(&library);
    }
    assert_ne!(
        file.intro_placement.len(),
        0,
        "file.intro_placement must not be empty"
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DashVector {
    id: String,
    source: String,
    pub(crate) entries: Vec<String>,
    dashing_after_moves: player::appearance::DashDuringMoves,
    began: player::appearance::DashStart,
    lost: player::appearance::DashEnd,
    dash: Dash,
}

#[test]
fn dash_from_moves_vectors() {
    let AppearanceVectors { file, .. } = read_file();
    for vector in &file.dash_from_moves {
        assert_ne!(vector.entries.len(), 0, "{}: cites no entry", vector.id);
        let report = DashReport {
            dashing_after_moves: vector.dashing_after_moves,
            began: vector.began,
            lost: vector.lost,
        };
        assert_eq!(
            report.dash(),
            vector.dash,
            "{} ({}): the dash from {report:?}",
            vector.id,
            vector.source
        );
    }
    assert_ne!(
        file.dash_from_moves.len(),
        0,
        "file.dash_from_moves must not be empty"
    );
}
