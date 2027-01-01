use super::Progress;
use super::passage::Timing;
use super::{
    Content, Fault, Frame, PictureSinks, RoomVideo, Rules, passage, quake, ridley, samus, station,
    warning,
};
use ::hud::{FinishedFrames, FrameCount, FrameOutputs, HudState};
use actors::shaft::pad::PadAndCover;
use actors::shaft::rotation::ElevatorLock;
use effects::quake::{Offset, Time};
use play::{RoomCounts, RoomSequences};
use player::health::PlayedFrame;
use player::movement::Samus;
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
    pub const fn commit(&mut self, next: Self) {
        *self = next;
    }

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PhysicalControls {
    pub sample: player::controls::ControllerSample,
    pub bindings: types::save_files::ControlBindings,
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

pub(super) struct OrdinaryCandidate {
    pub player: samus::RoomTurn,
    pub movement: Samus,
    pub pad_cover: PadAndCover,
    pub enemies: station::Enemies,
    pub health: PlayedFrame,
    pub palette: Palettes,
}

impl AsRef<player::PlayerReport> for OrdinaryCandidate {
    fn as_ref(&self) -> &player::PlayerReport {
        &self.player.report
    }
}

impl OrdinaryCandidate {
    const fn cover(&mut self, placed: PadAndCover) {
        self.pad_cover = placed;
    }

    pub(super) fn completed_camera_subject(&self) -> Option<camera::Samus> {
        let completed = &self.player.report;
        let outcome = completed.outcome.as_ref()?;
        let motion = camera::Motion::Runs(outcome.completed_motion(&completed.samus));
        Some(camera_subject(&completed.samus, motion))
    }

    pub(super) const fn held_camera_subject(&self) -> camera::Samus {
        camera_subject(&self.movement, camera::Motion::Held)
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

pub(super) struct Drawn {
    pub body: play::DrawnBody<OrdinaryCandidate, super::RoomBody>,
    pub hud: super::hud::HudTurn,
}

pub(super) type OrdinarySamples = play::OrdinarySamples<OrdinaryCandidate, super::RoomBody>;

pub(super) type OrdinaryDoors = play::OrdinaryDoors<
    OrdinaryCandidate,
    super::RoomBody,
    effects::quake::State,
    Offset,
    effects::quake::Effects,
    Option<ElevatorLock>,
>;

impl OrdinaryReceivers<'_> {
    pub(super) const fn of<'a>(
        state: &'a mut super::State,
        work: &'a RoomTurnFrame<'_>,
    ) -> OrdinaryReceivers<'a> {
        OrdinaryReceivers {
            state,
            turn: work.turn,
            clock: *work.clock,
            progress: work.progress,
            content: work.content,
            rules: work.rules,
        }
    }

    pub(super) fn drawn(&mut self, selected: OrdinaryCandidate) -> Result<Drawn, Fault> {
        let mut hud = None;
        let body = play::OrdinaryRoom::of(selected)
            .pad(|candidate| self.pad(candidate))
            .completed_subject(OrdinaryCandidate::completed_camera_subject)
            .held_subject(OrdinaryCandidate::held_camera_subject)
            .blocks(&self.block_opportunity(), |candidate, frame| {
                self.blocks(candidate, frame)
            })?
            .camera(|subject, screens| self.camera(subject, screens))?
            .body(|candidate, camera| self.draw_body(candidate, camera, &mut hud))?;
        Ok(Drawn {
            body,
            hud: hud.ok_or(Fault::Hud)?,
        })
    }

    fn draw_body(
        &self,
        candidate: &OrdinaryCandidate,
        camera: &camera::Camera,
        pending: &mut Option<super::hud::HudTurn>,
    ) -> Result<super::RoomBody, Fault> {
        let picture = self.body(candidate, camera)?;
        let _ = pending.insert(self.hud_turn(candidate)?);
        Ok(picture)
    }
    pub(super) fn doors(&self, samples: OrdinarySamples) -> Result<OrdinaryDoors, Fault> {
        samples
            .flight(|candidate| self.flight(candidate))?
            .reach(|candidate| self.reach(candidate))?
            .quake_sample(|&quake| effects::quake::drawn_offset(quake, Time::Running))
            .quake_advance(quake::update)?
            .door(|candidate, camera, hud| self.door(candidate, camera, hud))
    }

    pub(super) fn pad(&self, candidate: &mut OrdinaryCandidate) {
        let placed = self.state.station.pad(
            &mut candidate.movement,
            &self.rules.ceres,
            &self.content.pad_program,
        );
        candidate.cover(placed);
    }

    pub(super) const fn block_opportunity(&self) -> play::BlockOpportunity {
        play::BlockOpportunity {
            previous: self.state.camera,
            run: self.turn.passing.admitted.blocks,
        }
    }

    pub(super) fn blocks(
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

    pub(super) fn camera(
        &self,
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

    pub(super) fn body(
        &self,
        candidate: &OrdinaryCandidate,
        camera: &camera::Camera,
    ) -> Result<super::RoomBody, Fault> {
        self.play_body_picture(candidate, camera.position())
    }

    fn hud_turn(&self, candidate: &OrdinaryCandidate) -> Result<super::hud::HudTurn, Fault> {
        let hud = self.turn.hud;
        Ok(super::hud::HudTurn {
            clock: self.clock,
            supplies: self.progress.inventory.supplies,
            hud,
            after: super::hud::PostMoveHud {
                pose: candidate.movement.pose,
                unfitted_position: candidate.player.early_map_position,
                energy: candidate.health.state.energy.whole,
                countdown_start: warning::countdown_start(candidate.enemies.warning.as_ref())?,
            },
        })
    }

    pub(super) fn flight(
        &self,
        candidate: &mut OrdinaryCandidate,
    ) -> Result<effects::quake::State, Fault> {
        ridley::flyby_effects(
            &candidate.enemies,
            &mut candidate.movement,
            ridley::RoomColours {
                content: self.content,
                sets: self.state.passage.room.owner_sets(self.content)?,
            },
            &mut candidate.palette,
        )
    }

    pub(super) fn reach(
        &self,
        candidate: &mut OrdinaryCandidate,
    ) -> Result<Option<ElevatorLock>, Fault> {
        self.state.late_shaft_turn(
            candidate,
            self.turn.inputs.liquid.start_slowdown,
            self.content,
        )
    }

    pub(super) fn door(
        &self,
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

#[cfg(test)]
mod tests;

pub(super) struct OrdinaryEffects<'a> {
    pub admitted: &'a passage::Admitted,
    pub samus: &'a player::PlayerReport,
    pub warning: Option<sound::EffectOffer>,
    pub hud: &'a FrameOutputs,
}

pub(super) fn ordinary_effects(
    sound: play::RoomSound,
    OrdinaryEffects {
        admitted,
        samus,
        warning,
        hud,
    }: OrdinaryEffects<'_>,
) -> Result<play::RoomSoundReport, Fault> {
    sound
        .finish(
            Some(samus),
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
            content: content.appearance.content(),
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
