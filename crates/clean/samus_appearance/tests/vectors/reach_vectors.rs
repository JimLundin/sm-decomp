//! Runs her clip at a forced recoil, at the elevator's reach and at the intro's standing
//! placements, and the dash her clip reads.

use samus_appearance::{
    AppearanceState, Clip, Control, Dash, DashReport, ElevatorReach, FramePart, Frames,
    Instruction, MoveEvent, Playhead, Rules, Sound, StandingClip, StandingPlacement, Step,
};
use serde::Deserialize;
use types::{Side, set_of};

use super::{
    Library, VectorContent, VectorInputs, action, asked, figure, frame, hold, play, read_file,
    slowdown, untouched,
};

/// An invented clip: step 0 shown for `frames`, then back to it.
fn held_clip(frames: u8) -> Clip {
    Clip {
        instructions: vec![
            Instruction::Show(hold(frames)),
            Instruction::Control(Control::Again(Step::FIRST)),
        ],
        kick: None,
        fast_fall: None,
        rising: None,
        contacts: std::collections::BTreeSet::new(),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecoilState {
    step: u8,
    left: u8,
    kept: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecoilVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    figure: String,
    figure_after: String,
    before: RecoilState,
    hold: u8,
    start_slowdown: u8,
    after: RecoilState,
    spin_ends: bool,
}

impl RecoilVector {
    fn run(&self, library: &Library) {
        let given = VectorInputs {
            pose: self.figure.clone(),
            pose_after: Some(self.figure_after.clone()),
            start_slowdown: self.start_slowdown,
            prepared: true,
            ..VectorInputs::default()
        };
        let mut frame = frame(&given, set_of([FramePart::Movement, FramePart::Drawing]));
        frame.inputs.moves[MoveEvent::ForcedRecoil] = true;
        let clip = held_clip(self.hold);
        let content = VectorContent {
            clips: vec![
                (frame.inputs.figure, &clip),
                (frame.inputs.figure_after, &clip),
            ],
            library,
        };
        let state = |given: &RecoilState| AppearanceState {
            kept_action: action(&given.kept),
            ..untouched().with_playhead(Playhead {
                step: Step(given.step),
                time_left: Frames(given.left),
            })
        };
        let (after, outputs) = play(state(&self.before), &frame, &content, &Rules::VANILLA);
        let (id, source) = (&self.id, &self.source);
        assert_eq!(after, state(&self.after), "{id} ({source}): her State");
        let spin_ended = asked(&outputs) == [Sound::SpinEnded];
        assert_eq!(
            spin_ended, self.spin_ends,
            "{id} ({source}): the spin's end"
        );
    }
}

/// Her State with her clip on `playhead`.
trait WithPlayhead {
    fn with_playhead(self, playhead: Playhead) -> Self;
}

impl WithPlayhead for AppearanceState {
    fn with_playhead(self, playhead: Playhead) -> Self {
        Self {
            animation: self.animation.with_playhead(playhead),
            ..self
        }
    }
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied recoil vectors executed"
)]
fn recoil_restart_vectors() {
    let (file, library) = read_file();
    for vector in &file.recoil_restart {
        vector.run(&library);
    }
    println!("{} recoil vectors passed", file.recoil_restart.len());
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Playing {
    step: u8,
    left: u8,
}

impl Playing {
    const fn playhead(&self) -> Playhead {
        Playhead {
            step: Step(self.step),
            time_left: Frames(self.left),
        }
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
pub struct ReachVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    figure: String,
    before: Playing,
    reach: Option<Reach>,
    hold: u8,
    #[serde(default)]
    start_slowdown: u8,
    figure_after: String,
    after: Playing,
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied elevator reach vectors executed"
)]
fn elevator_reach_vectors() {
    let (file, library) = read_file();
    for vector in &file.elevator_reach {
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
            .map(|reach| (reach.figure(), &standing))
            .into_iter()
            .collect();
        let content = VectorContent {
            clips,
            library: &library,
        };
        let before = untouched().with_playhead(vector.before.playhead());
        let mut state = before;
        let drawn = state
            .reach_elevator(reach, figure(&vector.figure), &content)
            .expect("expected the standing clip");
        let (id, source) = (&vector.id, &vector.source);
        assert_eq!(
            drawn,
            figure(&vector.figure_after),
            "{id} ({source}): her figure"
        );
        assert_eq!(
            state,
            before.with_playhead(vector.after.playhead()),
            "{id} ({source}): her State"
        );
    }
    println!(
        "{} elevator reach vectors passed",
        file.elevator_reach.len()
    );
}

/// A placement as the file names it: a room start, the handoff, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
enum Placement {
    RoomStart,
    Handoff,
    None,
}

/// One placement standing her facing left in the intro, as the file's header gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlacementVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    placement: Placement,
    placed: Option<String>,
    figure: String,
    remembered: String,
    before: Playing,
    hold: u8,
    #[serde(default)]
    start_slowdown: u8,
    after: Playing,
}

impl PlacementVector {
    /// The placement the vector gives: none for "None", else its placed figure, her last
    /// remembered pose and the start slowdown. Room starts and the handoff place alike.
    fn placement(&self) -> Option<StandingPlacement> {
        let placed = self.placed.as_deref();
        match self.placement {
            Placement::None => {
                assert_eq!(placed, None, "{}: expected no placed pose", self.id);
                None
            }
            Placement::RoomStart | Placement::Handoff => Some(StandingPlacement {
                figure: figure(
                    placed.unwrap_or_else(|| panic!("{}: expected a placed pose", self.id)),
                ),
                remembered: figure(&self.remembered).pose,
                start_slowdown: slowdown(self.start_slowdown),
            }),
        }
    }

    /// Answers the placement from her State with her clip on `before`: her clip on `after`, the
    /// rest of her State as it was, and the figure she is drawn in the placed one, or hers
    /// where there is no placement.
    fn run(&self, library: &Library) {
        let placement = self.placement();
        let standing = held_clip(self.hold);
        let clips = placement
            .map(|placement| (placement.figure, &standing))
            .into_iter()
            .collect();
        let content = VectorContent { clips, library };
        let before = untouched().with_playhead(self.before.playhead());
        let mut state = before;
        let was = figure(&self.figure);
        let drawn = state
            .place_standing(placement, was, &content)
            .expect("expected the placed pose's clip");
        let (id, source) = (&self.id, &self.source);
        assert_eq!(
            drawn,
            placement.map_or(was, |placement| placement.figure),
            "{id} ({source}): her figure"
        );
        assert_eq!(
            state,
            before.with_playhead(self.after.playhead()),
            "{id} ({source}): her State"
        );
    }
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied intro placement vectors executed"
)]
fn intro_placement_vectors() {
    let (file, library) = read_file();
    assert!(
        !file.intro_placement.is_empty(),
        "expected intro placements in the file"
    );
    for vector in &file.intro_placement {
        vector.run(&library);
    }
    println!(
        "{} intro placement vectors passed",
        file.intro_placement.len()
    );
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DashVector {
    id: String,
    source: String,
    /// The entries it checks, which `tests/spec.rs` holds to the spec.
    #[serde(rename = "entries")]
    pub(super) _entries: Vec<String>,
    dashing_after_moves: bool,
    began: bool,
    lost: bool,
    dash: Dash,
}

#[test]
#[expect(
    clippy::print_stdout,
    reason = "report the number of supplied dash vectors executed"
)]
fn dash_from_moves_vectors() {
    let (file, _) = read_file();
    for vector in &file.dash_from_moves {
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
    println!("{} dash vectors passed", file.dash_from_moves.len());
}
