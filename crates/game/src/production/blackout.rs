pub(crate) mod body;
mod hud;
mod live_room;
mod picture;
use super::save_files;
use crate::exact::save_files::Format;
use crate::samus_appearance_bridge::elevator::Art as StandingArt;
use crate::state::video::{Oam, StandingStrips, Video, VramTransfer};
use ::hud::{Countdown, CountdownInputs, CountdownPicture, FinishedFrames};
use ::save_files::{PendingAction, RunSnapshot};
pub use body::StandingFrame;
use data::assets::countdown::Figures;
pub use hud::{HudContent, LockedHud};
pub use live_room::{LiveRoom, ReadyForBlank, TransferFault};
pub use picture::Platform;
use render::light::ScreenLight;
use scenes::blackout::{BlackoutCut as Part, PassSprite, Reach, RoomPass, Surroundings};
use scenes::blackout::{
    BlackoutPhase, BlackoutState, DepartureHandoff, FlightRoute, Health, Mover, OrdinaryHudInputs,
    ShaftStage, TimerActivity, TimerCentiseconds, TimerSprite, WorkPass,
};
pub use scenes::blackout::{Request, RoomWork, SoundChannel};
use serde::{Deserialize, Serialize};
use types::save_files::ExploredCells;
use types::supplies::Supplies;
use types::{Area, StationId};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub figures: Figures,
    pub graphics: data::dma::Graphics,
    pub format: Format,
    pub standing: Option<StandingArt>,
    pub hud: Option<HudContent>,
    pub ordinary: Option<OrdinaryHudInputs>,
    pub scoped_supplies: Option<Supplies>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owners {
    pub scene: BlackoutState,
    pub countdown: Countdown,
    pub files: save_files::State,
    pub run: RunSnapshot,
    pub live_map: ExploredCells,
    pub location: (Area, StationId),
    pub health: player::health::State,
    pub random: shared_random::RandomSequence,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub owners: crate::production::blackout::Owners,
    pub video: Box<Video>,
    pub platform: Option<Platform>,
    pub hud: Option<LockedHud>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Fresh { reached: bool },
    Interrupted,
    VerticalEnded,
    SaveCompleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub work: Work,
    pub publish: bool,
    pub standing: Option<StandingFrame>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    pub run: DepartureHandoff,
    pub health: player::health::State,
    pub oam: Oam,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Output {
    pub requests: Vec<Request>,
    pub dispatch: Option<Box<Dispatch>>,
    pub standing_publication: StandingStrips,
    pub regular_publication: Vec<VramTransfer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    State,
    Timer,
    Hud,
    OrdinaryHud,
    HudInput(crate::production::played::UnproducedInput),
    Picture,
    StandingPicture,
    StandingPose,
    StandingArt,
    Save(save_files::Fault),
    Sprites(crate::production::sprite_budget::Refusal),
}

impl State {
    pub(super) fn output(
        &mut self,
        content: &Content,
        cut: Cut,
    ) -> Result<super::ProductionOutputs, super::ProductionFault> {
        let supplies = content
            .scoped_supplies
            .ok_or(super::ProductionFault::Unsupported(
                super::Unsupported::Blackout(Fault::OrdinaryHud),
            ))?;
        self.step(cut, content, supplies)
            .map(|out| super::ProductionOutputs::Blackout(Box::new(out)))
            .map_err(|why| super::ProductionFault::Unsupported(super::Unsupported::Blackout(why)))
    }

    pub(super) fn validate(&self, content: &Content) -> Result<(), Fault> {
        let o = &self.owners;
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
            .map_or(o.countdown, |hud| hud.model.countdown);
        if self.hud.is_some() != content.hud.is_some()
            || self.hud.is_some() && o.countdown != Countdown::Dormant
        {
            return Err(Fault::Hud);
        }
        if !prepared && (waiting || self.platform.is_some())
            || matches!(s.phase, BlackoutPhase::Dispatched(_)) && prepared
            || (waiting || retired) != (s.light == ScreenLight::BLACK)
            || retired != (s.timer.activity == TimerActivity::Retired)
            || retired != (s.shaft == ShaftStage::Cleared)
            || retired != matches!(countdown, Countdown::Dormant)
            || saving != matches!(o.files.cartridge.pending, PendingAction::Write { .. })
            || retired && !prepared && s.published.light != ScreenLight::BLACK
            || self.video.memory.vram.len() != crate::state::video::VRAM_WORDS
        {
            return Err(Fault::State);
        }
        Ok(())
    }

    pub fn advance(&mut self, cut: Cut, content: &Content) -> Result<Output, Fault> {
        let mut next = self.clone();
        let supplies = content.scoped_supplies.ok_or(Fault::OrdinaryHud)?;
        let output = next.step(cut, content, supplies)?;
        *self = next;
        Ok(output)
    }

    pub(super) fn step(
        &mut self,
        cut: Cut,
        content: &Content,
        supplies: Supplies,
    ) -> Result<Output, Fault> {
        let requests = match cut.work {
            Work::Fresh { reached } => self.begin(reached, cut.standing, content, supplies)?,
            Work::Interrupted => self.part(Part::Continue, cut)?,
            Work::VerticalEnded => self.part(Part::VerticalIntervalEnded, cut)?,
            Work::SaveCompleted => self.part(Part::SaveCompleted, cut)?,
        };
        let o = &mut self.owners;
        let mut dispatch = None;
        for request in &requests {
            match request {
                Request::PrepareSpriteOnly => {
                    picture::sprites_only(&mut self.video.batch.registers);
                }
                Request::CaptureEscapeSave(FlightRoute::ZebesFlight) => {
                    let (area, station) = o.location;
                    let mut capture = o.run.clone();
                    capture.profile.energy.count = o.health.energy.whole.get();
                    save_files::advance(
                        &mut o.files.cartridge,
                        &content.format,
                        save_files::Input::Write {
                            cut: ::save_files::SaveCut::CeresEscape { area, station },
                            run: &capture,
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
                        hud.model.countdown = Countdown::Dormant;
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
        crate::exact::light::write(&mut self.video.batch.registers, o.scene.light);
        let (standing_publication, regular_publication) = self.publish(cut, content)?;
        Ok(Output {
            requests,
            dispatch,
            standing_publication,
            regular_publication,
        })
    }

    fn part(&mut self, part: Part, cut: Cut) -> Result<Vec<Request>, Fault> {
        if cut.standing.is_some() {
            return Err(Fault::StandingPicture);
        }
        Ok(scenes::blackout::advance(&mut self.owners.scene, part))
    }

    fn begin(
        &mut self,
        reached: bool,
        standing: Option<StandingFrame>,
        content: &Content,
        supplies: Supplies,
    ) -> Result<Vec<Request>, Fault> {
        let ordinary = content.ordinary.as_ref().ok_or(Fault::OrdinaryHud)?;
        let o = &self.owners;
        let health = Health {
            energy: o.health.energy.whole,
        };
        let language = o.run.profile.settings.language;
        let surroundings = |reach, timer_sprites| Surroundings {
            reach,
            timer_sprites,
            health,
            supplies,
            ordinary_hud: ordinary.clone(),
            language,
        };
        let mut asked = o.scene.clone();
        let plan = scenes::blackout::advance(
            &mut asked,
            Part::Begin(surroundings(Reach::NotReached, Vec::new())),
        );
        let Some(Request::RoomPass(pass)) = plan.first() else {
            if standing.is_some() {
                return Err(Fault::StandingPicture);
            }
            self.owners.scene = asked;
            return Ok(plan);
        };
        let (reach, timer_sprites) = self.room(pass, reached, standing, content)?;
        let requests = scenes::blackout::advance(
            &mut self.owners.scene,
            Part::Begin(surroundings(reach, timer_sprites)),
        );
        if requests.first() != plan.first() {
            return Err(Fault::State);
        }
        Ok(requests)
    }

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
        let o = owners;
        let timer = match (&pass.work, hud.as_mut(), &content.hud) {
            (RoomWork::Locked(bar), Some(hud), Some(assets)) => {
                hud.prepare(assets, bar, &mut video.batch)?
            }
            (work, None, None) => {
                let (mover, finished) = match work {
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
            shared_random::advance_random(&mut o.random);
        }
        Ok((reach, timer_sprites))
    }

    fn publish(
        &mut self,
        cut: Cut,
        content: &Content,
    ) -> Result<(StandingStrips, Vec<VramTransfer>), Fault> {
        let mut serviced = StandingStrips::default();
        let mut regular = Vec::new();
        let queued = self.video.batch.standing_strips;
        let scene = &mut self.owners.scene;
        let unpublished = matches!(scene.pass, WorkPass::Prepared(_));
        if cut.publish {
            let colours = picture::colours(&self.video.batch.cgram)?;
            scenes::blackout::advance(scene, Part::Published(Box::new(colours)));
            if unpublished && matches!(scene.pass, WorkPass::Finished) {
                if self.video.batch.sprites.0 != 0 {
                    self.video.batch.finalise_oam();
                }
                self.video.commit_registers();
                self.video.upload_oam_and_cgram();
                if queued != StandingStrips::default() {
                    let art = content
                        .standing
                        .as_ref()
                        .filter(|art| {
                            crate::samus_appearance_bridge::elevator::accepts(art, queued)
                        })
                        .ok_or(Fault::StandingPicture)?;
                    serviced = self.video.publish_standing_strips(art);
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
