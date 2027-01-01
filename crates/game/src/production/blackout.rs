use super::played::frame;
use super::played::front_end::Cartridge;
use super::played::save_snapshot::SaveLocation;
pub(crate) mod body;
mod hud;
mod live_room;
mod picture;
use super::save_files;
use crate::exact::encode::display;
use crate::exact::save_files::Format;
use crate::state::video::{StandingStrips, Video, VramTransfer};
use ::hud::{Countdown, CountdownInputs, CountdownPicture, FinishedFrames};
use ::save_files::{PendingAction, RunSnapshot};
pub use body::StandingFrame;
use data::assets::countdown::Figures;
use data::assets::samus::body::Standing;
pub use hud::{HudContent, LockedHud};
pub use live_room::{
    Blank, LiveInputs, LiveRoom, LiveWork, RoomCut, RoomDeparture, RoomEntry, RoomMachine,
    RoomScreen, TransferFault, Transferred,
};
pub use picture::{Platform, Tables};
use render::light::ScreenLight;
use scenes::blackout::{
    BlackoutCut, CarriedOwners, ElevatorReach, PassSprite, PreparedPicture, Reach, RoomOpportunity,
    RoomPass, RoomPassResult,
};
use scenes::blackout::{
    BlackoutPhase, BlackoutState, Counts, DepartureHandoff, FinishedPasses, FlightRoute, Health,
    Mover, OrdinaryHudInputs, ShaftStage, StatusBarFrames, TimerActivity, TimerCentiseconds,
    WorkPass,
};
pub use scenes::blackout::{Request, RoomWork};
use serde::{Deserialize, Serialize};
use types::save_files::ExploredCells;
use types::supplies::Supplies;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Content {
    pub figures: Figures,
    pub format: Format,
    pub standing: Option<Standing>,
    pub hud: Option<HudContent>,
    pub ordinary: Option<OrdinaryHudInputs>,
    pub scoped_supplies: Option<Supplies>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Owners {
    pub scene: BlackoutState,
    pub countdown: Countdown,
    pub run: RunSnapshot,
    pub live_map: ExploredCells,
    pub location: SaveLocation,
    pub health: player::health::State,
}

impl Owners {
    fn begin_scene(&mut self, scene: BlackoutState) {
        self.scene = scene;
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub owners: crate::production::blackout::Owners,
    pub sprites: picture::Tables,
    pub cursor: render::budget::Cursor,
    pub colours: crate::exact::encode::staged::Staged<render::Palette, render::Palette>,
    pub platform: Option<Platform>,
    pub hud: Option<LockedHud>,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Machine {
    pub video: Video,
    pub cartridge: Cartridge,
    pub clock: frame::State,
}

impl Machine {
    fn commit(&mut self, next: Self) {
        *self = next;
    }

    pub const fn view(&self) -> MachineView<'_> {
        MachineView {
            video: Some(&self.video),
            cartridge: &self.cartridge,
        }
    }
}

pub struct MachineView<'a> {
    pub video: Option<&'a Video>,
    pub cartridge: &'a Cartridge,
}

pub struct MachineWork<'a> {
    pub video: &'a mut Video,
    pub cartridge: &'a mut Cartridge,
    pub clock: &'a mut frame::State,
}

pub struct Supplied<'a> {
    pub content: &'a Content,
    pub supplies: Supplies,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Fresh(ElevatorArrival),
    Interrupted,
    VerticalEnded,
    SaveCompleted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElevatorArrival {
    Continuing,
    Reached,
}

pub use rooms::doors::PassagePublication;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cut {
    pub work: Work,
    pub publication: PassagePublication,
    pub standing: Option<StandingFrame>,
}

impl Cut {
    fn reach(self, time: ::hud::TimeLeft) -> Reach {
        if self.work == Work::Fresh(ElevatorArrival::Reached) {
            Reach::Reached(ElevatorReach {
                hold: ElevatorReach::FULL_HOLD,
                countdown: TimerCentiseconds(time.hundredths()),
            })
        } else {
            Reach::NotReached
        }
    }

    fn check_standing(self, body: Option<StandingFrame>) -> Result<(), Fault> {
        if body == self.standing {
            Ok(())
        } else {
            Err(Fault::StandingPicture)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    pub run: DepartureHandoff,
    pub colours: render::Palette,
    pub health: player::health::State,
    pub sprites: render::sprite::SpriteTable,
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
    HudInput(crate::production::hud::UnproducedInput),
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
        work: MachineWork<'_>,
        content: &Content,
        cut: Cut,
    ) -> Result<Output, super::ProductionFault> {
        let supplies = content
            .scoped_supplies
            .ok_or(super::ProductionFault::Unsupported(
                super::Unsupported::Blackout(Fault::OrdinaryHud),
            ))?;
        self.step(work, cut, Supplied { content, supplies })
            .map_err(|why| super::ProductionFault::Unsupported(super::Unsupported::Blackout(why)))
    }

    pub(super) fn validate(
        &self,
        MachineView { video, cartridge }: MachineView<'_>,
        content: &Content,
    ) -> Result<(), Fault> {
        let o = &self.owners;
        let s = &o.scene;
        let countdown = self.hud.as_ref().map(|hud| &hud.model.countdown);
        let active_countdown = countdown.unwrap_or(&o.countdown);
        if self.hud.is_some() != content.hud.is_some()
            || self.hud.is_some() && o.countdown != Countdown::Dormant
        {
            return Err(Fault::Hud);
        }
        if !is_prepared(&s.pass) && (is_waiting(s.phase) || self.platform.is_some())
            || matches!(s.phase, BlackoutPhase::Dispatched(_)) && is_prepared(&s.pass)
            || (is_waiting(s.phase) || is_retired(s.phase)) != (s.light == ScreenLight::BLACK)
            || is_retired(s.phase) != (s.timer.activity == TimerActivity::Retired)
            || is_retired(s.phase) != (s.shaft == ShaftStage::Cleared)
            || is_retired(s.phase) != matches!(active_countdown, Countdown::Dormant)
            || matches!(s.phase, BlackoutPhase::Saving(_))
                != matches!(cartridge.state.pending, PendingAction::Write { .. })
            || is_retired(s.phase)
                && !is_prepared(&s.pass)
                && s.published.light != ScreenLight::BLACK
            || self.sprites.published.rules() != self.cursor.rules
            || self.sprites.prepared.rules() != self.cursor.rules
            || !video.is_some_and(|image| image.batch.sprites == self.cursor)
            || !Video::has_valid_image(video)
        {
            Err(Fault::State)
        } else {
            Ok(())
        }
    }

    pub fn advance(
        &mut self,
        machine: &mut Machine,
        cut: Cut,
        content: &Content,
    ) -> Result<Output, Fault> {
        let mut next = self.clone();
        let mut next_machine = machine.clone();
        let supplies = content.scoped_supplies.ok_or(Fault::OrdinaryHud)?;
        let output = next.step(
            MachineWork {
                video: &mut next_machine.video,
                cartridge: &mut next_machine.cartridge,
                clock: &mut next_machine.clock,
            },
            cut,
            Supplied { content, supplies },
        )?;
        *self = next;
        machine.commit(next_machine);
        Ok(output)
    }

    /// Continue suspended work without producing a display image.
    pub fn resume_suspended(
        &mut self,
        cartridge: &mut Cartridge,
        clock: &mut frame::State,
        cut: Cut,
        content: &Content,
    ) -> Result<Vec<Request>, Fault> {
        let mut state = self.clone();
        let mut saved = cartridge.clone();
        let mut step = Step {
            state: &mut state,
            video: None,
            cartridge: &mut saved,
            clock: *clock,
        };
        let output = step.advance(cut, content, None)?;
        clock.commit(step.clock);
        *self = state;
        *cartridge = saved;
        Ok(output.requests)
    }

    pub(super) fn step(
        &mut self,
        MachineWork {
            video,
            cartridge,
            clock,
        }: MachineWork<'_>,
        cut: Cut,
        Supplied { content, supplies }: Supplied<'_>,
    ) -> Result<Output, Fault> {
        let mut step = Step {
            state: self,
            video: Some(video),
            cartridge,
            clock: *clock,
        };
        let output = step.advance(cut, content, Some(supplies));
        clock.commit(step.clock);
        output
    }
}

struct Step<'a> {
    state: &'a mut State,
    video: Option<&'a mut Video>,
    cartridge: &'a mut Cartridge,
    clock: frame::State,
}

fn escape_capture(run: &RunSnapshot, energy: types::WholeEnergy) -> RunSnapshot {
    let base = run.clone();
    let profile = base.profile.clone();
    let stock = profile.energy;
    RunSnapshot {
        profile: ::save_files::PlayerProfile {
            energy: types::supplies::Stock {
                count: energy.get(),
                ..stock
            },
            ..profile
        },
        ..base
    }
}

impl Step<'_> {
    fn advance(
        &mut self,
        cut: Cut,
        content: &Content,
        supplies: Option<Supplies>,
    ) -> Result<Output, Fault> {
        let requests = match cut.work {
            Work::Fresh(_) => self.begin(cut, content, supplies.ok_or(Fault::State)?)?,
            Work::Interrupted => self.part(BlackoutCut::Continue, cut)?,
            Work::VerticalEnded => self.part(BlackoutCut::VerticalIntervalEnded, cut)?,
            Work::SaveCompleted => self.part(BlackoutCut::SaveCompleted, cut)?,
        };
        let dispatch = self.fulfill_all(&requests, content)?;
        if let Some(video) = self.video.as_deref_mut() {
            crate::exact::light::write(&mut video.batch.registers, self.state.owners.scene.light);
        }
        let PublishedVideo { standing, regular } = self.publish(cut, content)?;
        Ok(Output {
            requests,
            dispatch,
            standing_publication: standing,
            regular_publication: regular,
        })
    }

    fn fulfill_all(
        &mut self,
        requests: &[Request],
        content: &Content,
    ) -> Result<Option<Box<Dispatch>>, Fault> {
        requests
            .iter()
            .try_fold(None, |run, ask| self.then_fulfill(run, ask, content))
    }

    fn then_fulfill(
        &mut self,
        dispatch: Option<Box<Dispatch>>,
        request: &Request,
        content: &Content,
    ) -> Result<Option<Box<Dispatch>>, Fault> {
        self.fulfill(request, content).map(|run| run.or(dispatch))
    }

    fn fulfill(
        &mut self,
        request: &Request,
        content: &Content,
    ) -> Result<Option<Box<Dispatch>>, Fault> {
        let o = &mut self.state.owners;
        match request {
            Request::PrepareSpriteOnly => {
                if let Some(video) = self.video.as_deref_mut() {
                    display::blackout_sprites_only(video);
                }
                Ok(None)
            }
            Request::CaptureEscapeSave(FlightRoute::ZebesFlight) => {
                self.capture_escape_save(&content.format).map(|()| None)
            }
            Request::FinishSaveWrite => save_files::advance(
                self.cartridge,
                content.format.rules(),
                save_files::Input::FinishWrite,
            )
            .map(|_| None)
            .map_err(Fault::Save),
            Request::PrepareStationExplosion(_) => {
                let countdown = self
                    .state
                    .hud
                    .as_mut()
                    .map(|hud| &mut hud.model.countdown)
                    .unwrap_or(&mut o.countdown);
                *countdown = Countdown::Dormant;
                Ok(None)
            }
            Request::DispatchExplosion(run) => Ok(Some(self.dispatch(run))),
            Request::RoomPass(_)
            | Request::LockStanding
            | Request::DisableShaftInterrupts
            | Request::Music(_)
            | Request::Effect(_) => Ok(None),
        }
    }

    fn capture_escape_save(&mut self, format: &Format) -> Result<(), Fault> {
        let o = &self.state.owners;
        let SaveLocation { area, station } = o.location;
        let capture = escape_capture(&o.run, o.health.energy.whole);
        let _ = save_files::advance(
            self.cartridge,
            format.rules(),
            save_files::Input::Write {
                cut: ::save_files::SaveCut::CeresEscape { area, station },
                run: &capture,
                live_map: &o.live_map,
                stage: ::save_files::WriteStage::PayloadWritten,
            },
        )
        .map_err(Fault::Save)?;
        Ok(())
    }

    fn dispatch(&self, run: &DepartureHandoff) -> Box<Dispatch> {
        Box::new(Dispatch {
            run: run.clone(),
            colours: self.state.colours.published.clone(),
            health: self.state.owners.health,
            sprites: self.state.sprites.published.clone(),
        })
    }

    fn scene_cut(&mut self, part: BlackoutCut) -> Vec<Request> {
        let mut counts = counts(self.clock);
        let requests = scenes::blackout::advance(&mut self.state.owners.scene, &mut counts, part);
        let StatusBarFrames(status_bar_frames) = counts.status_bar_frames;
        self.clock = frame::State {
            finished_frames: counts.finished.completed(),
            count: ::hud::FrameCount(status_bar_frames),
            random: self.clock.random,
        };
        requests
    }

    fn part(&mut self, part: BlackoutCut, cut: Cut) -> Result<Vec<Request>, Fault> {
        cut.check_standing(None)?;
        Ok(self.scene_cut(part))
    }

    fn begin(
        &mut self,
        cut: Cut,
        content: &Content,
        supplies: Supplies,
    ) -> Result<Vec<Request>, Fault> {
        let ordinary = content.ordinary.as_ref().ok_or(Fault::OrdinaryHud)?;
        let o = &self.state.owners;
        let owners = CarriedOwners {
            health: Health {
                energy: o.health.energy.whole,
            },
            supplies,
            ordinary_hud: ordinary.clone(),
            language: o.run.profile.settings.language,
        };
        let mut scene = o.scene.clone();
        let requests = match scenes::blackout::offer(&mut scene, counts(self.clock), owners) {
            RoomOpportunity::Pass(grant) => {
                let result = self.room(grant.pass(), cut, content)?;
                grant.finish(&mut scene, result)
            }
            RoomOpportunity::Dispatched(handoff) => {
                cut.check_standing(None)?;
                Vec::from([Request::DispatchExplosion(handoff)])
            }
            RoomOpportunity::Withheld => {
                cut.check_standing(None)?;
                Vec::new()
            }
        };
        self.state.owners.begin_scene(scene);
        Ok(requests)
    }

    fn room(
        &mut self,
        pass: &RoomPass,
        cut: Cut,
        content: &Content,
    ) -> Result<RoomPassResult, Fault> {
        let timer = self.timer_picture(pass, content)?;
        let CountdownPicture::Shown { time, .. } = timer else {
            return Err(Fault::Timer);
        };
        let reach = cut.reach(time);
        let PassPictures {
            timer: picture,
            standing,
        } = pass
            .sprites
            .iter()
            .try_fold(PassPictures::NONE, |prepared, sprite| match sprite {
                PassSprite::Countdown => picture::draw(
                    &mut self.video.as_deref_mut().ok_or(Fault::State)?.batch,
                    &mut self.state.sprites.prepared,
                    &mut self.state.cursor,
                    &content.figures,
                    timer,
                )
                .map(|timer_sprites| PassPictures {
                    timer: PreparedPicture { timer_sprites },
                    ..prepared
                }),
                PassSprite::StandingPicture => {
                    self.standing(cut.standing, content)
                        .map(|standing| PassPictures {
                            standing,
                            ..prepared
                        })
                }
            })?;
        cut.check_standing(standing)?;
        self.spend_play_frames(pass.play_frames);
        shared_random::advance_random_by(&mut self.clock.random, u16::from(pass.random_draws));
        Ok(RoomPassResult { reach, picture })
    }

    fn spend_play_frames(&mut self, play_frames: u8) {
        let o = &mut self.state.owners;
        for _ in 0..play_frames {
            o.run
                .profile
                .record_play_time(session::play_time::after_work(
                    o.run.profile.play_time,
                    o.health.energy.whole,
                    session::modes::WorkStart::Began,
                ));
        }
    }

    fn timer_picture(
        &mut self,
        pass: &RoomPass,
        content: &Content,
    ) -> Result<CountdownPicture, Fault> {
        match (&pass.work, self.state.hud.as_mut(), &content.hud) {
            (RoomWork::Locked(bar), Some(hud), Some(assets)) => hud.prepare(
                assets,
                bar,
                &mut self.video.as_deref_mut().ok_or(Fault::State)?.batch,
            ),
            (work, None, None) => self.countdown(pass, work),
            _ => Err(Fault::Hud),
        }
    }

    fn countdown(&mut self, pass: &RoomPass, work: &RoomWork) -> Result<CountdownPicture, Fault> {
        let o = &mut self.state.owners;
        let CountdownMove { mover, finished } = match work {
            RoomWork::Ordinary => CountdownMove {
                mover: Mover::Player,
                finished: FinishedPasses(self.clock.finished_frames),
            },
            RoomWork::Locked(bar) => CountdownMove {
                mover: bar.mover,
                finished: bar.finished,
            },
        };
        let inputs = CountdownInputs {
            runs: hud::runs(pass.countdown()),
            start: None,
            finished: FinishedFrames(finished.completed()),
        };
        Ok(o.countdown
            .play(inputs, hud::moved_by(mover))
            .map_err(|_| Fault::Timer)?
            .picture)
    }

    fn standing(
        &mut self,
        standing: Option<StandingFrame>,
        content: &Content,
    ) -> Result<Option<StandingFrame>, Fault> {
        let Some(art) = &content.standing else {
            return Ok(None);
        };
        let frame = standing.ok_or(Fault::StandingPicture)?;
        body::prepare(
            &mut self.video.as_deref_mut().ok_or(Fault::State)?.batch,
            &mut self.state.sprites.prepared,
            &mut self.state.cursor,
            frame,
            art,
        )?;
        Ok(Some(frame))
    }

    fn publish(&mut self, cut: Cut, content: &Content) -> Result<PublishedVideo, Fault> {
        let unpublished = matches!(self.state.owners.scene.pass, WorkPass::Prepared(_));
        if !cut.publication.should_publish() {
            return Ok(PublishedVideo::default());
        }
        let _ = self.scene_cut(BlackoutCut::Published);
        if !unpublished || !matches!(self.state.owners.scene.pass, WorkPass::Finished) {
            return Ok(PublishedVideo::default());
        }
        self.state.colours.install(None, cut.publication);
        picture::publish(&mut self.state.sprites, &mut self.state.cursor)?;
        let platform = self.state.platform.take();
        let Some(video) = self.video.as_deref_mut() else {
            return Ok(PublishedVideo::default());
        };
        video.batch.stage_oam(&crate::exact::sprites::table::encode(
            &self.state.sprites.published,
            &video.batch.oam,
        ));
        video.batch.stage_palette(&self.state.colours.prepared);
        video.publish_blackout_display().map_err(Fault::Sprites)?;
        let standing = video.publish_standing_strips(content.standing.as_ref())?;
        let regular = video.process_vram_writes();
        if let Some(platform) = platform {
            platform.publish(video)?;
        }
        Ok(PublishedVideo { standing, regular })
    }
}

struct PassPictures {
    timer: PreparedPicture,
    standing: Option<StandingFrame>,
}

impl PassPictures {
    const NONE: Self = Self {
        timer: PreparedPicture {
            timer_sprites: Vec::new(),
        },
        standing: None,
    };
}

#[derive(Default)]
struct PublishedVideo {
    standing: StandingStrips,
    regular: Vec<VramTransfer>,
}

const fn counts(
    frame::State {
        count: ::hud::FrameCount(count),
        finished_frames,
        ..
    }: frame::State,
) -> Counts {
    Counts {
        finished: FinishedPasses(finished_frames),
        status_bar_frames: StatusBarFrames(count),
    }
}

const fn is_prepared(pass: &WorkPass) -> bool {
    matches!(pass, WorkPass::Prepared(_))
}

const fn is_retired(phase: BlackoutPhase) -> bool {
    matches!(
        phase,
        BlackoutPhase::Explosion(_) | BlackoutPhase::Dispatched(_)
    )
}

const fn is_waiting(phase: BlackoutPhase) -> bool {
    matches!(phase, BlackoutPhase::Saving(_) | BlackoutPhase::AwaitBlank)
}

struct CountdownMove {
    mover: Mover,
    finished: FinishedPasses,
}

#[cfg(test)]
pub(in crate::production) mod tests;
