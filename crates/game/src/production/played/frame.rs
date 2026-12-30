use super::Progress;
use super::passage::Timing;
use super::{
    Content, Fault, Frame, Outputs, PictureSinks, RoomVideo, Rules, passage, quake, ridley, samus,
    station, warning,
};
use ::hud::{FinishedFrames, FrameCount, FrameOutputs, HudState, PassageInputs};
use actors::shaft::pad::PadAndCover;
use actors::shaft::rotation::ElevatorLock;
use effects::quake::{Effects, Offset, Time};
use play::{RoomCounts, RoomSequences};
use player::health::PlayedFrame;
use player::movement::{JumpButton, Samus};
use render::Palettes;
use rooms::doors::{Exports, Finishing, Report};
use scenes::blackout::FinishedPasses;
use sound::EffectSender;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct State {
    pub count: FrameCount,
    pub finished_frames: u16,
    pub random: shared_random::RandomSequence,
}

pub struct Screen<'a> {
    pub video: &'a mut crate::state::video::Video,
    pub clock: &'a mut State,
}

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

    pub(super) fn drawn(self, timing: Timing) -> shared_random::RandomSequence {
        RoomSequences {
            carried: self.random,
            supplied: None,
        }
        .opening(timing.work_begun)
    }

    pub(super) const fn after(
        self,
        finishing: Finishing,
        random: shared_random::RandomSequence,
    ) -> Self {
        let RoomCounts {
            frame,
            finished: FinishedFrames(finished_frames),
        } = RoomCounts {
            frame: self.count,
            finished: FinishedFrames(self.finished_frames),
        }
        .after(finishing);
        Self {
            count: frame,
            finished_frames,
            random,
        }
    }

    pub(super) const fn advance(
        &mut self,
        finishing: Finishing,
        random: shared_random::RandomSequence,
    ) {
        let Self {
            count,
            finished_frames,
            random: next,
        } = self.after(finishing, random);
        self.count = count;
        self.finished_frames = finished_frames;
        self.random = next;
    }

    pub(super) const fn finish_passes(&mut self, FinishedPasses(finished): FinishedPasses) {
        self.finished_frames = finished;
    }
}

#[must_use]
pub(in crate::production) const fn parity(count: u16) -> types::Parity {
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
        shared_random::advance_random_by(&mut random, drawn);
        let finished_frames = types::bounded::add_words(self.finished_frames, finished)
            .value
            .get();
        Self::opening(finished_frames, random)
    }
}

pub(super) fn draw(mut random: shared_random::RandomSequence) -> shared_random::RandomSequence {
    let _ = shared_random::advance_random(&mut random);
    random
}

pub struct RoomTurnFrame<'a> {
    pub room_video: &'a mut RoomVideo,
    pub clock: &'a mut State,
    pub progress: &'a mut Progress,
    pub turn: Frame<'a>,
    pub content: &'a Content,
    pub rules: &'a Rules,
    pub sinks: PictureSinks,
}

impl RoomTurnFrame<'_> {
    pub(super) const fn sprite_work<'work>(
        &'work mut self,
        enemies: &'work mut super::station::Enemies,
    ) -> super::ridley_picture::SpriteWork<'work> {
        super::ridley_picture::SpriteWork {
            room_video: self.room_video,
            sinks: self.sinks,
            enemies,
            content: self.content,
        }
    }
}

pub(super) struct RoomWork<'a> {
    pub state: &'a mut super::State,
    pub frame: RoomTurnFrame<'a>,
}

impl play::RoomWork for RoomWork<'_> {
    type Outcome = Outputs;
    type Refusal = Fault;

    fn preparation(self) -> Result<Self::Outcome, Self::Refusal> {
        let mut frame = self.frame;
        self.state.prepare(&mut frame)
    }

    fn passage(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.pass(self.frame)
    }

    fn play(self) -> Result<Self::Outcome, Self::Refusal> {
        self.state.play(self.frame)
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

impl OrdinaryCandidate {
    const fn cover(&mut self, placed: PadAndCover) {
        self.pad_and_cover = placed;
    }
}

pub(super) struct OrdinaryReceivers<'a> {
    pub state: &'a mut super::State,
    pub turn: Frame<'a>,
    pub clock: State,
    pub progress: &'a Progress,
    pub content: &'a Content,
    pub rules: &'a Rules,
}

const fn camera_subject(
    current: &player::movement::Samus,
    motion: camera::Motion,
) -> camera::Samus {
    camera::Samus {
        position: current.position,
        facing: current.pose.facing,
        motion,
    }
}

impl play::OrdinaryRoom for OrdinaryReceivers<'_> {
    type Candidate = OrdinaryCandidate;
    type Camera = camera::Camera;
    type CameraSubject = camera::Samus;
    type Body = super::RoomBody;
    type Quake = effects::quake::State;
    type DrawShake = Offset;
    type QuakeEffects = Effects;
    type Reach = Option<ElevatorLock>;
    type Refusal = Fault;

    fn pad(&mut self, candidate: &mut OrdinaryCandidate) {
        let placed = self.state.station.pad(
            &mut candidate.movement,
            &self.rules.ceres,
            &self.content.pad_program,
        );
        candidate.cover(placed);
    }

    fn player_report(candidate: &OrdinaryCandidate) -> &player::PlayerReport {
        &candidate.player.report
    }

    fn block_opportunity(&self) -> tilemap::Run {
        self.turn.passing.admitted.blocks
    }

    fn previous_camera(&self) -> camera::Camera {
        self.state.camera
    }

    fn blocks(
        &mut self,
        _: &mut OrdinaryCandidate,
        frame: tilemap::Frame,
    ) -> Result<tilemap::Screens, Fault> {
        let room = &mut self.state.passage.room;
        room.blocks
            .step_scroll(&tilemap::Rules::default(), &room.content, frame)
            .cloned()
            .map_err(Fault::Blocks)
    }

    fn completed_camera_subject(&self, candidate: &OrdinaryCandidate) -> Option<camera::Samus> {
        let completed = &candidate.player.report;
        let outcome = completed.outcome.as_ref()?;
        let motion = camera::Motion::Runs(outcome.completed_motion(&completed.samus));
        Some(camera_subject(&completed.samus, motion))
    }

    fn held_camera_subject(&self, candidate: &OrdinaryCandidate) -> camera::Samus {
        camera_subject(&candidate.movement, camera::Motion::Held)
    }

    fn camera(
        &mut self,
        samus: camera::Samus,
        screens: &tilemap::Screens,
    ) -> Result<camera::Camera, Fault> {
        let inputs = self.turn.inputs.camera_frame;
        let frame = camera::Frame {
            samus,
            room: &self.state.passage.room.camera,
            screens: &screens.kinds,
            lead: camera::LeadChanges {
                room_build: camera::RoomBuild::Unchanged,
                boss_sets: inputs.lead_set,
            },
            time: inputs.time,
        };
        super::camera::follow(self.state.camera, &self.rules.camera, &frame)
    }

    fn body(
        &mut self,
        candidate: &OrdinaryCandidate,
        camera: &camera::Camera,
    ) -> Result<Self::Body, Fault> {
        self.play_body_picture(candidate, camera.position())
    }

    fn hud(&mut self, candidate: &OrdinaryCandidate) -> Result<play::HudSample, Fault> {
        let hud = self.turn.hud;
        self.state.hud_frame(
            super::hud::HudTurn {
                clock: self.clock,
                supplies: self.progress.inventory.supplies,
                hud,
                after: super::hud::PostMoveHud {
                    pose: candidate.movement.pose,
                    unfitted_position: candidate.player.early_map_position,
                    energy: candidate.health.state.energy.whole,
                    countdown_start: warning::countdown_start(candidate.enemies.warning.as_ref())?,
                },
            },
            self.content,
            self.rules,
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
            candidate,
            self.turn.inputs.liquid.start_slowdown,
            self.content,
        )
    }

    fn quake_sample(&mut self, &quake: &Self::Quake) -> Offset {
        effects::quake::drawn_offset(quake, Time::Running)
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
        let work = super::Work {
            passing: self.turn.passing,
            timer: super::hud::countdown_begun(hud),
            content: self.content,
            doors: self.rules.doors,
        };
        let scene = passage::scene(&candidate.movement, camera, &candidate.palette);
        self.state
            .passage
            .in_play(&candidate.player.report, scene, &work)
    }
}

pub(super) struct PassageReceivers<'a> {
    pub state: &'a super::State,
    pub visit: play::JumpHistoryVisit,
    pub pad_program: &'a actors::shaft::pad::PadProgram,
    pub held: JumpButton,
    pub ceres: actors::population::rules::Rules,
}

impl play::PassageRoom for PassageReceivers<'_> {
    type Pad = PadAndCover;

    fn jump_history(&mut self, drawn: &mut player::State, _: &Report) {
        passage::write_jump_history(drawn, self.visit, self.held);
    }

    fn pad(&mut self, moved: &mut Samus, report: &Report) -> PadAndCover {
        play::passage_pad(report, self.state.station.pad_and_cover, |_| {
            self.state.station.pad(moved, &self.ceres, self.pad_program)
        })
    }

    fn hud(&mut self, report: &Report) -> PassageInputs {
        super::hud::out_of_play(report)
    }
}

#[cfg(test)]
mod tests;

pub(super) struct OrdinaryEffects<'a> {
    pub admitted: &'a passage::Admitted,
    pub her: &'a player::PlayerReport,
    pub warning: Option<sound::EffectOffer>,
    pub hud: &'a FrameOutputs,
}

pub(super) fn ordinary_effects(
    sound: play::RoomSound,
    OrdinaryEffects {
        admitted,
        her,
        warning,
        hud,
    }: OrdinaryEffects<'_>,
) -> Result<play::RoomSoundReport, Fault> {
    sound
        .finish(
            Some(her),
            &hud.events,
            play::OrdinarySoundOffers {
                warning,
                held_drawing: None,
                late_population: None,
                service: admitted.audio.service,
            },
        )
        .map_err(Fault::Sound)
}

pub(super) struct PassageEffects<'a> {
    pub inputs: &'a super::Inputs,
    pub content: &'a Content,
    pub admitted: &'a passage::Admitted,
    pub room: &'a Report,
    pub visit: play::JumpHistoryVisit,
    pub actors: sound::PopulationSoundOffers,
}

impl super::State {
    pub(super) fn effect_sender(&self, content: &Content) -> Result<EffectSender, Fault> {
        EffectSender::restore(&content.effect_bank, self.sender.clone()).map_err(Fault::Sound)
    }

    pub(super) fn passage_effects(
        &self,
        PassageEffects {
            inputs,
            content,
            admitted,
            room,
            visit,
            actors,
        }: PassageEffects<'_>,
    ) -> Result<play::RoomSoundReport, Fault> {
        let drawing = visit.drawing_sound(&self.samus);
        let appearance = play::PassageSoundAppearance {
            figure: self.samus.figure,
            progress: self.samus.appearance.animation.progress,
            shoot_held: player::appearance::ButtonHold::of(inputs.held, types::button::SHOOT),
            charge: inputs.charge,
            content: &content.appearance,
        };
        let sender = self.effect_sender(content)?;
        play::PassageRoomSound {
            actors,
            drawing,
            service: admitted.audio.service,
        }
        .run(sender, room, Some(appearance))
        .map_err(Fault::RoomSound)
    }
}
