//! The Ceres elevator's scheduler, the interrupted room picture and its two-stage cartridge save.
pub(super) mod body;
mod hud;
mod live_room;
mod picture;
use super::save_files;
use crate::exact::save_files::Format;
use crate::samus_appearance_bridge::elevator::Art as StandingArt;
use crate::state::video::{Oam, StandingStrips, Video, VramTransfer};
pub use body::StandingFrame;
use canonical::{
    Canonical,
    model::{Model, Pinned},
};
use data::assets::countdown::Figures;
pub use hud::{HudContent, LockedHud};
use interface_hud::{Countdown, CountdownInputs, CountdownPicture, FinishedFrames};
pub use live_room::{LiveRoom, TransferFault};
pub use picture::Platform;
use screens_blackout::{Cut as Part, PassSprite, Reach, RoomPass, Surroundings};
pub use screens_blackout::{Request, RoomWork, SoundChannel};
use serde::{Deserialize, Serialize};
use types::ceres_blackout::{
    BlackoutLight, BlackoutPhase, BlackoutState, CarriedRun, FlightRoute, Health, Mover,
    OrdinaryHudInputs, ShaftStage, TimerActivity, TimerCentiseconds, TimerSprite, WorkPass,
};
use types::save_files::{ExploredCells, PendingAction, RunSnapshot};
use types::{Area, StationId};

/// The immutable timer art and the cartridge format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    /// The timer's frame and digits.
    pub figures: Figures,
    /// ROM banks referenced by the room's regular VRAM queue.
    pub graphics: data::pose::tiles::Graphics,
    /// The selected cartridge format.
    pub format: Format,
    /// Imported body art when the selected scope includes Samus's standing picture.
    pub standing: Option<StandingArt>,
    /// Art and held inputs for the locked HUD.
    pub hud: Option<HudContent>,
    /// The HUD inputs the last ordinary frame left, which each new cut hands the scene
    /// (`LockedStatusBar`). None where the scope has no producer for one of them.
    pub ordinary: Option<OrdinaryHudInputs>,
}

/// Owners carried from the shaft. The HUD and save files retain their own complete state.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owners {
    /// Blackout rule state, including the queued picture identities.
    pub scene: BlackoutState,
    /// Running timer in a scope that selects only the countdown.
    pub countdown: Countdown,
    /// Cartridge, active slot and pending write.
    pub files: save_files::State,
    /// The live profile, map history and progress to capture.
    pub run: RunSnapshot,
    /// The actual explored map in the room.
    pub live_map: ExploredCells,
    /// Area and station of the running room.
    pub location: (Area, StationId),
    /// Actual current Health.
    pub health: samus_health::State,
    /// Room's shared RNG.
    pub random: types::RandomSequence,
}

/// Wire representation of the variable-length cartridge and run owners.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnersPin;
impl Pinned for OwnersPin {
    type State = Owners;
    const NAME: &'static str = "ceres-elevator-blackout-v1";
    // The wire test combines the traced scene with actual fixed-length cartridge owners.
    const SHAPE: u64 = 0x5033_9CA9_0162_A71D;
}

/// The production continuation, including the prepared and published pictures.
#[derive(Canonical, Clone, Debug, PartialEq, Eq)]
pub struct State {
    /// Current collection of semantic owners.
    pub owners: Model<OwnersPin>,
    /// E2's pending batch and its live display.
    pub video: Box<Video>,
    /// A platform write to drain with the prepared room batch.
    pub platform: Option<Platform>,
    /// The complete HUD selected for the locked room's regular transfer.
    pub hud: Option<LockedHud>,
}

/// Which continuation the interrupted main strand reached.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    /// A fresh room or scene opportunity. B8 supplies the elevator reach after motion.
    Fresh {
        /// The shaft reached the elevator during this turn.
        reached: bool,
    },
    /// No work supplied by the scheduler.
    Interrupted,
    /// The shaft may prepare its display and begin writing.
    VerticalEnded,
    /// The cartridge can publish the checks on its pending payload.
    SaveCompleted,
}

/// Scheduling stimuli. The shaft supplies its reach once, after motion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    /// Work the scheduler admits.
    pub work: Work,
    /// The display services the requested NMI.
    pub publish: bool,
    /// Drawing inputs supplied by Movement, her clip, the shaft and the camera.
    pub standing: Option<StandingFrame>,
}

/// First new opportunity after publication. The caller transfers these live owners to the station.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    /// The run the scene carries to the explosion (`DepartureHandoff`).
    pub run: CarriedRun,
    /// Her whole Health State, which continues across the handoff.
    pub health: samus_health::State,
    /// The published sprites in full. Residual for screens-blackout's next round: the carried
    /// run names only the timer's sprite looks, not their places or the rest of the OAM.
    pub oam: Oam,
}

/// Ordered owner intents and the one-shot receiving scene.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    /// Lock, room, audio and handoff requests in production order.
    pub requests: Vec<Request>,
    /// Consumed only on a fresh work opportunity.
    pub dispatch: Option<Box<Dispatch>>,
    /// Samus's tile sources that video serviced on this cut.
    pub standing_publication: StandingStrips,
    /// The regular uploads serviced by the room's NMI.
    pub regular_publication: Vec<VramTransfer>,
}

/// The selected scope cannot consume this continuation or asset.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Current phase and its consumers disagree.
    State,
    /// Timer cannot advance or draw.
    Timer,
    /// Missing HUD inputs, output cells or event consumers.
    Hud,
    /// The scope has no producer for an input the last ordinary frame left the HUD
    /// (`OrdinaryHudInputs`), which every new cut hands the scene.
    OrdinaryHud,
    /// The locked HUD's frame could carry an input the blackout has no producer for.
    HudInput(crate::production::played::UnproducedInput),
    /// Unavailable room graphics.
    Picture,
    /// The draw opportunity and its pending resources disagree.
    StandingPicture,
    /// The current pose is outside the standing drawing.
    StandingPose,
    /// The admitted facing and clip step have no imported body art.
    StandingArt,
    /// Cartridge refused the request.
    Save(save_files::Fault),
    /// The sprite budget can't place a draw.
    Sprites(crate::production::sprite_budget::Refusal),
}

impl State {
    pub(super) fn output(
        &mut self,
        content: &Content,
        cut: Cut,
    ) -> Result<super::ProductionOutputs, super::ProductionFault> {
        self.step(cut, content)
            .map(|out| super::ProductionOutputs::Blackout(Box::new(out)))
            .map_err(|why| super::ProductionFault::Unsupported(super::Unsupported::Blackout(why)))
    }

    pub(super) fn validate(&self, content: &Content) -> Result<(), Fault> {
        let o = &self.owners.0;
        let s = &o.scene;
        let prepared = matches!(s.pass, WorkPass::Prepared(_));
        let retired = matches!(
            s.phase,
            BlackoutPhase::Explosion(_) | BlackoutPhase::Dispatched(_)
        );
        let waiting = matches!(
            s.phase,
            BlackoutPhase::Saving(_) | BlackoutPhase::AwaitBlank
        );
        let saving = matches!(s.phase, BlackoutPhase::Saving(_));
        let countdown = self
            .hud
            .as_ref()
            .map_or(o.countdown, |hud| hud.model.0.countdown);
        if self.hud.is_some() != content.hud.is_some()
            || self.hud.is_some() && o.countdown != Countdown::Dormant
        {
            return Err(Fault::Hud);
        }
        if !prepared && (waiting || self.platform.is_some())
            || matches!(s.phase, BlackoutPhase::Dispatched(_)) && prepared
            || (waiting || retired) != (s.light == BlackoutLight::ForcedBlank)
            || retired != (s.timer.activity == TimerActivity::Retired)
            || retired != (s.shaft == ShaftStage::Cleared)
            || retired != matches!(countdown, Countdown::Dormant)
            || saving != matches!(o.files.cartridge.pending, PendingAction::Write { .. })
            || retired && !prepared && s.published.light != BlackoutLight::ForcedBlank
            || self.video.memory.vram.len() != crate::state::video::VRAM_WORDS
        {
            return Err(Fault::State);
        }
        Ok(())
    }

    /// Hand the cut to the scene part by part and carry out what it answers.
    ///
    /// # Errors
    /// An unavailable consumer leaves the prior continuation intact.
    pub fn advance(&mut self, cut: Cut, content: &Content) -> Result<Output, Fault> {
        let mut next = self.clone();
        let output = next.step(cut, content)?;
        *self = next;
        Ok(output)
    }

    pub(super) fn step(&mut self, cut: Cut, content: &Content) -> Result<Output, Fault> {
        let requests = match cut.work {
            Work::Fresh { reached } => self.begin(reached, cut.standing, content)?,
            Work::Interrupted => self.part(Part::Continue, cut)?,
            Work::VerticalEnded => self.part(Part::VerticalIntervalEnded, cut)?,
            Work::SaveCompleted => self.part(Part::SaveCompleted, cut)?,
        };
        let o = &mut self.owners.0;
        let mut dispatch = None;
        for request in &requests {
            match request {
                Request::PrepareSpriteOnly => {
                    picture::sprites_only(&mut self.video.batch.registers);
                }
                Request::CaptureEscapeSave(FlightRoute::ZebesFlight) => {
                    let (area, station) = o.location;
                    o.run.profile.energy.current = o.health.energy.whole.get();
                    save_files::advance(
                        &mut o.files.cartridge,
                        &content.format,
                        save_files::Input::Write {
                            cut: ::save_files::SaveCut::CeresEscape { area, station },
                            run: &o.run,
                            live_map: &o.live_map,
                            stage: ::save_files::WriteStage::PayloadWritten,
                        },
                    )
                    .map_err(Fault::Save)?;
                }
                Request::FinishSaveWrite => {
                    save_files::advance(
                        &mut o.files.cartridge,
                        &content.format,
                        save_files::Input::FinishWrite,
                    )
                    .map_err(Fault::Save)?;
                }
                Request::PrepareStationExplosion(_) => {
                    if let Some(hud) = &mut self.hud {
                        hud.model.0.countdown = Countdown::Dormant;
                    } else {
                        o.countdown = Countdown::Dormant;
                    }
                }
                Request::DispatchExplosion(run) => {
                    dispatch = Some(Box::new(Dispatch {
                        run: (**run).clone(),
                        health: o.health,
                        oam: self.video.memory.oam,
                    }));
                }
                Request::RoomPass(_)
                | Request::StandAndLock
                | Request::DisableShaftInterrupts
                | Request::StopMusic(_)
                | Request::Silence(_) => {}
            }
        }
        picture::light(&mut self.video.batch.registers, o.scene.light);
        let (standing_publication, regular_publication) = self.publish(cut, content)?;
        Ok(Output {
            requests,
            dispatch,
            standing_publication,
            regular_publication,
        })
    }

    /// A part of a cut that begins no new work, which draws nothing.
    fn part(&mut self, part: Part, cut: Cut) -> Result<Vec<Request>, Fault> {
        if cut.standing.is_some() {
            return Err(Fault::StandingPicture);
        }
        Ok(screens_blackout::advance(&mut self.owners.0.scene, part))
    }

    /// Spec: `CutsMakeWork`. A cut that begins new work goes to the scene, which says what it
    /// does; a room pass it names runs here before the scene takes the pass's timer sprites.
    ///
    /// Residual for screens-blackout's next round, of the shape of `ceres_doors::blocking`: the
    /// scene takes the sprites the timer's owner draws in the same `Begin` that tells the owner
    /// how to draw them, so a copy of the scene is asked first and the answer checked to name
    /// the same pass.
    fn begin(
        &mut self,
        reached: bool,
        standing: Option<StandingFrame>,
        content: &Content,
    ) -> Result<Vec<Request>, Fault> {
        let ordinary = content.ordinary.as_ref().ok_or(Fault::OrdinaryHud)?;
        let o = &self.owners.0;
        let health = Health {
            energy: o.health.energy.whole,
            capacity: ordinary.capacity,
        };
        let language = o.run.profile.settings.language;
        let surroundings = |reach, timer_sprites| Surroundings {
            reach,
            timer_sprites,
            health,
            ordinary_hud: ordinary.clone(),
            language,
        };
        let mut asked = o.scene.clone();
        let plan = screens_blackout::advance(
            &mut asked,
            Part::Begin(surroundings(Reach::NotReached, Vec::new())),
        );
        let Some(Request::RoomPass(pass)) = plan.first() else {
            if standing.is_some() {
                return Err(Fault::StandingPicture);
            }
            self.owners.0.scene = asked;
            return Ok(plan);
        };
        let (reach, timer_sprites) = self.room(pass, reached, standing, content)?;
        let requests = screens_blackout::advance(
            &mut self.owners.0.scene,
            Part::Begin(surroundings(reach, timer_sprites)),
        );
        if requests.first() != plan.first() {
            return Err(Fault::State);
        }
        Ok(requests)
    }

    /// Spec: `LockedRoomPass`. Run the room pass the scene names: the countdown and the locked
    /// status bar from its inputs, its sprites in its order, then its play time and random
    /// draws. Gives the reach the shaft reports, at the time the pass left the timer, and the
    /// timer's sprites.
    fn room(
        &mut self,
        pass: &RoomPass,
        reached: bool,
        standing: Option<StandingFrame>,
        content: &Content,
    ) -> Result<(Reach, Vec<TimerSprite>), Fault> {
        let Self {
            owners, video, hud, ..
        } = self;
        let o = &mut owners.0;
        let timer = match (&pass.work, hud.as_mut(), &content.hud) {
            (RoomWork::Locked(bar), Some(hud), Some(assets)) => {
                hud.prepare(assets, bar, &mut video.batch)?
            }
            (work, None, None) => {
                let (mover, finished) = match work {
                    // Residual R5 for screens-blackout's next round: the model's ordinary pass
                    // doesn't say who moves her, so game supplies the player until it does.
                    RoomWork::Ordinary => (Mover::Player, o.scene.finished),
                    RoomWork::Locked(bar) => (bar.mover, bar.finished),
                };
                let inputs = CountdownInputs {
                    runs: hud::runs(pass.countdown()),
                    start: None,
                    finished: FinishedFrames(finished.0),
                };
                o.countdown
                    .play(inputs, hud::moved_by(mover))
                    .map_err(|_| Fault::Timer)?
                    .picture
            }
            _ => return Err(Fault::Hud),
        };
        let CountdownPicture::Shown { time, .. } = timer else {
            return Err(Fault::Timer);
        };
        let reach = if reached {
            Reach::Reached(TimerCentiseconds(time.hundredths()))
        } else {
            Reach::NotReached
        };
        let mut timer_sprites = Vec::new();
        let mut body = None;
        for sprite in &pass.sprites {
            match sprite {
                PassSprite::Countdown => {
                    timer_sprites = picture::draw(&mut video.batch, &content.figures, timer)?;
                }
                PassSprite::StandingPicture => {
                    if let Some(art) = &content.standing {
                        let frame = standing.ok_or(Fault::StandingPicture)?;
                        body::prepare(&mut video.batch, frame, art)?;
                        body = Some(frame);
                    }
                }
            }
        }
        if body != standing {
            return Err(Fault::StandingPicture);
        }
        for _ in 0..pass.play_frames {
            o.run.profile.play_time =
                super::played::play_time::after_work(o.run.profile.play_time, o.health, true);
        }
        for _ in 0..pass.random_draws {
            game_random::advance_random(&mut o.random);
        }
        Ok((reach, timer_sprites))
    }

    /// Spec: `CutsMakeWork`. The requested NMI hands the scene the colours it shows; the
    /// picture publishes when the scene takes an unpublished pass.
    fn publish(
        &mut self,
        cut: Cut,
        content: &Content,
    ) -> Result<(StandingStrips, Vec<VramTransfer>), Fault> {
        let mut serviced = StandingStrips::default();
        let mut regular = Vec::new();
        let queued = self.video.batch.standing_strips;
        let scene = &mut self.owners.0.scene;
        let unpublished = matches!(scene.pass, WorkPass::Prepared(_));
        if cut.publish {
            let colours = picture::colours(&self.video.batch.cgram)?;
            screens_blackout::advance(scene, Part::Published(Box::new(colours)));
            if unpublished && matches!(scene.pass, WorkPass::Finished) {
                if self.video.batch.sprites.0.0 != 0 {
                    self.video.batch.finalise_oam();
                }
                self.video.commit_registers();
                self.video.upload_oam_and_cgram();
                if queued != StandingStrips::default() {
                    let art = content
                        .standing
                        .as_ref()
                        .filter(|art| art.accepts(queued))
                        .ok_or(Fault::StandingPicture)?;
                    serviced = self.video.publish_standing_strips(&art.graphics);
                }
                regular = self.video.process_vram_writes(&content.graphics);
                if let Some(platform) = self.platform.take() {
                    platform.publish(&mut self.video)?;
                }
            }
        }
        Ok((serviced, regular))
    }
}

#[cfg(test)]
pub(in crate::production) mod tests;
