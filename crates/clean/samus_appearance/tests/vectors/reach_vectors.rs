//! Runs her clip at a forced recoil and at the elevator's reach, and the dash her clip reads.

use samus_appearance::{
    AppearanceState, Clip, Control, Dash, DashReport, ElevatorReach, FramePart, Frames,
    Instruction, MoveEvent, Playhead, Rules, Sound, StandingClip, Step,
};
use serde::Deserialize;
use types::{Side, set_of};

use super::{
    Library, VectorContent, VectorInputs, action, asked, behaviour, figure, frame, hold, play,
    read_file, slowdown, untouched,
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
pub(super) struct RecoilVector {
    id: String,
    source: String,
    pub(super) entries: Vec<String>,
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
        for entry in &vector.entries {
            behaviour(entry);
        }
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
pub(super) struct ReachVector {
    id: String,
    source: String,
    pub(super) entries: Vec<String>,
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
        for entry in &vector.entries {
            behaviour(entry);
        }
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

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct DashVector {
    id: String,
    source: String,
    pub(super) entries: Vec<String>,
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
        for entry in &vector.entries {
            behaviour(entry);
        }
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
