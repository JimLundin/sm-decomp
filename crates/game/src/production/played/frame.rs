use super::Progress;
use super::State as PlayedState;
use super::hud as played_hud;
use super::passage::Timing;
use super::{
    Content, Fault, Frame, Outputs, PictureSinks, RoomVideo, Rules, passage, quake, ridley, samus,
    station, warning,
};
use ::hud::{FinishedFrames, FrameCount, FrameOutputs, HudState, OutOfPlayInputs};
use actors::shaft::pad::PadAndCover;
use actors::shaft::picture::ShaftPictureOpportunity;
use actors::shaft::rotation::ElevatorLock;
use effects::quake::{Effects, Offset, Time};
use play::{RoomCounts, RoomSequences};
use player::health::PlayedFrame;
use player::movement::{JumpButton, Samus};
use render::Palettes;
use rooms::doors::{Exports, Finishing, Report};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    #[serde(with = "SavedFrameCount")]
    pub count: FrameCount,
    pub finished_frames: u16,
    pub random: shared_random::RandomSequence,
}

#[derive(serde::Serialize, serde::Deserialize)]
#[serde(remote = "FrameCount")]
struct SavedFrameCount(u8);

impl State {
    #[must_use]
    pub fn after_intro_frame(self, done: rooms::doors::PassageWork) -> Self {
        self.after(
            done.finishing(),
            if done.is_ready() {
                draw(self.random)
            } else {
                self.random
            },
        )
    }

    pub(super) fn drawn(
        self,
        timing: Timing,
        supplied: Option<shared_random::RandomSequence>,
    ) -> shared_random::RandomSequence {
        RoomSequences {
            carried: self.random,
            supplied,
        }
        .opening(timing.work_begun)
    }

    pub(super) const fn after(
        self,
        finishing: Finishing,
        random: shared_random::RandomSequence,
    ) -> Self {
        let counts = RoomCounts {
            frame: self.count,
            finished: FinishedFrames(self.finished_frames),
        }
        .after(finishing);
        Self {
            count: counts.frame,
            finished_frames: counts.finished.0,
            random,
        }
    }
}

#[must_use]
pub(super) const fn parity(count: u16) -> types::Parity {
    if count & 1 == 0 {
        types::Parity::Even
    } else {
        types::Parity::Odd
    }
}

impl State {
    #[must_use]
    pub const fn opening(finished_frames: u16, random: shared_random::RandomSequence) -> Self {
        Self {
            count: FrameCount(finished_frames.to_le_bytes()[0]),
            finished_frames,
            random,
        }
    }

    pub(super) fn after_opening(self, finished: u16, drawn: u16) -> Self {
        let mut random = self.random;
        for _ in 0..drawn {
            shared_random::advance_random(&mut random);
        }
        Self::opening(self.finished_frames.wrapping_add(finished), random)
    }
}

pub(super) fn draw(mut random: shared_random::RandomSequence) -> shared_random::RandomSequence {
    shared_random::advance_random(&mut random);
    random
}

pub(super) struct RoomWork<'state, 'input> {
    pub state: &'state mut super::State,
    pub owners: (
        &'state mut RoomVideo,
        &'state mut State,
        &'state mut Progress,
    ),
    pub frame: Frame<'input>,
    pub admitted: (&'state Content, &'state Rules, PictureSinks),
}

impl play::RoomWork for RoomWork<'_, '_> {
    type Outcome = Outputs;
    type Refusal = Fault;

    fn preparation(self) -> Result<Self::Outcome, Self::Refusal> {
        let (room_video, clock, progress) = self.owners;
        let (content, rules, sinks) = self.admitted;
        self.state.prepare(
            (room_video, clock, progress),
            self.frame.passing,
            (content, rules, sinks.display),
        )
    }

    fn passage(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.pass(self.owners, self.frame, self.admitted)
    }

    fn play(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.play(self.owners, self.frame, self.admitted)
    }
}

pub(super) struct OrdinaryCandidate {
    pub player: samus::RoomTurn,
    pub movement: Samus,
    pub pad_and_cover: PadAndCover,
    pub enemies: station::Enemies,
    pub health: PlayedFrame,
    pub palette: Palettes,
}

pub(super) struct OrdinaryReceivers<'a, 'input> {
    pub state: &'a PlayedState,
    pub turn: Frame<'input>,
    pub clock: State,
    pub progress: &'a Progress,
    pub room: &'a camera::Room,
    pub content: &'a Content,
    pub rules: &'a Rules,
}

impl play::OrdinaryRoom for OrdinaryReceivers<'_, '_> {
    type Candidate = OrdinaryCandidate;
    type Camera = camera::Camera;
    type CameraSubject = camera::Samus;
    type Body = (
        Option<Vec<player::appearance::BodyDraw>>,
        ShaftPictureOpportunity,
    );
    type Quake = effects::quake::State;
    type DrawShake = Offset;
    type QuakeEffects = Effects;
    type Reach = Option<ElevatorLock>;
    type Refusal = Fault;

    fn pad(&mut self, candidate: &mut OrdinaryCandidate) {
        candidate.pad_and_cover = self.state.station.pad(
            &mut candidate.movement,
            self.rules,
            &self.content.pad_program,
        );
    }

    fn completed_camera_subject(&self, candidate: &OrdinaryCandidate) -> Option<camera::Samus> {
        candidate.player.camera
    }

    fn held_camera_subject(&self, candidate: &OrdinaryCandidate) -> camera::Samus {
        super::super::camera_semantic::subject(&candidate.movement, None)
    }

    fn camera(&mut self, subject: camera::Samus) -> Result<camera::Camera, Fault> {
        let frame =
            super::super::camera_semantic::frame(subject, self.room, self.turn.inputs.camera_frame);
        super::camera::follow(self.state.camera, &self.rules.camera, &frame)
    }

    fn body(
        &mut self,
        candidate: &OrdinaryCandidate,
        camera: &camera::Camera,
    ) -> Result<Self::Body, Fault> {
        self.state.play_body_picture(
            (
                &candidate.player.report,
                candidate.health,
                camera.position(),
            ),
            (&candidate.enemies, self.turn.passing.timing),
            (self.turn.inputs, self.content),
        )
    }

    fn hud(&mut self, candidate: &OrdinaryCandidate) -> Result<(HudState, FrameOutputs), Fault> {
        self.state.hud_frame(
            (self.clock, self.progress),
            (
                self.turn.hud,
                played_hud::PostMoveHud {
                    pose: candidate.movement.pose,
                    position_before_pose_fit: candidate.player.early_map_position,
                    energy: candidate.health.state.energy.whole,
                    countdown_start: warning::countdown_start(candidate.enemies.warning.as_ref())?,
                },
            ),
            (self.content, self.rules),
        )
    }

    fn flight(&mut self, candidate: &mut OrdinaryCandidate) -> Result<Self::Quake, Fault> {
        ridley::flyby_effects(
            &candidate.enemies,
            &mut candidate.movement,
            self.content,
            &mut candidate.palette,
        )
    }

    fn reach(&mut self, candidate: &mut OrdinaryCandidate) -> Result<Self::Reach, Fault> {
        self.state.late_shaft_turn(
            &mut candidate.enemies,
            (&mut candidate.player.report, &mut candidate.movement),
            (self.turn.inputs, self.content),
        )
    }

    fn quake_sample(&mut self, quake: &Self::Quake) -> Offset {
        effects::quake::drawn_offset(*quake, Time::Running)
    }

    fn quake_advance(&mut self, quake: &mut Self::Quake) -> Result<Effects, Fault> {
        quake::update(quake)
    }

    fn door(
        &mut self,
        candidate: &OrdinaryCandidate,
        camera: &camera::Camera,
        hud: &HudState,
    ) -> Result<Exports, Fault> {
        self.state.export_played_doors(
            (self.turn.passing, self.content, self.rules),
            (&candidate.player.report, hud),
            (&candidate.movement, camera, &candidate.palette),
        )
    }
}

pub(super) struct PassageReceivers<'a, 'input> {
    pub state: &'a PlayedState,
    pub passing: &'input passage::Passing,
    pub pad_program: &'a actors::shaft::pad::PadProgram,
    pub held: JumpButton,
    pub rules: &'a Rules,
}

impl play::PassageRoom for PassageReceivers<'_, '_> {
    type Pad = PadAndCover;
    type Hud = OutOfPlayInputs<'static>;

    fn jump_history(&mut self, drawn: &mut player::State, report: &Report) {
        let visit = play::passage_jump_history(
            &self.state.passage.doors,
            self.passing.timing.work_begun,
            report,
        );
        passage::write_jump_history(drawn, visit, self.held);
    }

    fn pad(&mut self, moved: &mut Samus, report: &Report) -> PadAndCover {
        play::passage_pad(report, self.state.station.pad_and_cover, |_| {
            self.state.station.pad(moved, self.rules, self.pad_program)
        })
    }

    fn hud(&mut self, report: &Report) -> Self::Hud {
        played_hud::out_of_play(report)
    }
}

#[cfg(test)]
mod tests;
