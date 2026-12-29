use crate::zebes::content::SubtitleChoice;
use render::light::{AtEnd, FadeCount, FadeRow, Levels, Pace, Progress, Way, fade};
use serde::{Deserialize, Serialize};
use sound::{CueId, EffectOccasion, EffectOffer, MusicRequest};
use types::NamedStart;
use types::options::Language;
use types::supplies::Supplies;

use crate::blackout::entry::ElevatorReach;
use crate::blackout::hud::{CountdownRuns, Health, LockedStatusBar, Mover, OrdinaryHudInputs};
use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer, Counts, FinishedPasses,
    FlightRoute, PreparedPicture, ShaftStage, TimerActivity, TimerCentiseconds, TimerSprite,
    WaitPasses, WorkPass,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    NotReached,
    Reached(ElevatorReach),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPassResult {
    pub reach: Reach,
    pub picture: PreparedPicture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriedOwners {
    pub health: Health,
    pub supplies: Supplies,
    pub ordinary_hud: OrdinaryHudInputs,
    pub language: Language,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surroundings {
    pub owners: CarriedOwners,
    pub result: RoomPassResult,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BlackoutCut {
    Begin(Surroundings),
    Continue,
    VerticalIntervalEnded,
    SaveCompleted,
    Published,
}

pub const PLAY_FRAMES_PER_PASS: u8 = 1;

pub const RANDOM_DRAWS_PER_PASS: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomWork {
    Ordinary,
    Locked(LockedStatusBar),
}

impl RoomWork {
    #[must_use]
    pub const fn locked(&self) -> Option<&LockedStatusBar> {
        match self {
            Self::Locked(bar) => Some(bar),
            Self::Ordinary => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum PassSprite {
    Countdown,
    StandingPicture,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPass {
    pub work: RoomWork,
    pub sprites: Vec<PassSprite>,
    pub play_frames: u8,
    pub random_draws: u8,
}

impl RoomPass {
    #[must_use]
    pub const fn countdown(&self) -> CountdownRuns {
        match &self.work {
            RoomWork::Ordinary => CountdownRuns::Counts,
            RoomWork::Locked(bar) => bar.countdown,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureHandoff {
    pub finished: FinishedPasses,
    pub subtitles: SubtitleChoice,
    pub destination: NamedStart,
    pub sprites: Vec<TimerSprite>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    RoomPass(RoomPass),
    StandAndLock,
    DisableShaftInterrupts,
    PrepareSpriteOnly,
    CaptureEscapeSave(FlightRoute),
    FinishSaveWrite,
    Music(MusicRequest),
    Effect(EffectOffer),
    PrepareStationExplosion(FlightRoute),
    DispatchExplosion(Box<DepartureHandoff>),
}

pub fn advance(state: &mut BlackoutState, counts: &mut Counts, cut: BlackoutCut) -> Vec<Request> {
    match cut {
        BlackoutCut::Begin(surroundings) => begin(state, *counts, surroundings),
        BlackoutCut::Continue => Vec::new(),
        BlackoutCut::VerticalIntervalEnded => state.vertical_interval_ended(),
        BlackoutCut::SaveCompleted => state.save_completed(),
        BlackoutCut::Published => {
            state.publish(counts);
            Vec::new()
        }
    }
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub enum RoomOpportunity {
    Pass(RoomGrant),
    Dispatched(Box<DepartureHandoff>),
    Withheld,
}

impl RoomOpportunity {
    #[must_use]
    pub fn grant(self) -> Option<RoomGrant> {
        match self {
            Self::Pass(grant) => Some(grant),
            Self::Dispatched(_) | Self::Withheld => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassEnd {
    Shaft,
    Wait(WaitPasses),
    Dim,
}

#[must_use]
#[derive(Debug, PartialEq, Eq)]
pub struct RoomGrant {
    pass: RoomPass,
    end: PassEnd,
}

enum RoomFollowUp {
    PassOnly,
    LockPlayer,
}

impl RoomGrant {
    #[must_use]
    pub const fn pass(&self) -> &RoomPass {
        &self.pass
    }

    #[must_use]
    pub fn complete(self, scene: &mut BlackoutState, result: RoomPassResult) -> Vec<Request> {
        match scene.complete_pass(&self.pass, self.end, result) {
            RoomFollowUp::LockPlayer => Vec::from([Request::StandAndLock]),
            RoomFollowUp::PassOnly => Vec::new(),
        }
    }

    #[must_use]
    pub fn finish(self, scene: &mut BlackoutState, result: RoomPassResult) -> Vec<Request> {
        match scene.complete_pass(&self.pass, self.end, result) {
            RoomFollowUp::LockPlayer => {
                Vec::from([Request::RoomPass(self.pass), Request::StandAndLock])
            }
            RoomFollowUp::PassOnly => Vec::from([Request::RoomPass(self.pass)]),
        }
    }
}

pub fn offer(state: &mut BlackoutState, counts: Counts, owners: CarriedOwners) -> RoomOpportunity {
    match (state.phase, &state.pass) {
        (BlackoutPhase::Shaft, WorkPass::Finished) => {
            grant(state, RoomWork::Ordinary, PassEnd::Shaft)
        }
        (BlackoutPhase::Hold(wait), WorkPass::Finished) => {
            let bar = locked_status_bar(counts, owners);
            grant(state, RoomWork::Locked(bar), PassEnd::Wait(wait))
        }
        (BlackoutPhase::Fade, WorkPass::Finished) => {
            let bar = locked_status_bar(counts, owners);
            grant(state, RoomWork::Locked(bar), PassEnd::Dim)
        }
        (BlackoutPhase::Explosion(route), WorkPass::Finished) => RoomOpportunity::Dispatched(
            Box::new(state.dispatch(counts.finished, route, owners.language)),
        ),
        (
            BlackoutPhase::Shaft
            | BlackoutPhase::Hold(_)
            | BlackoutPhase::Fade
            | BlackoutPhase::Explosion(_),
            WorkPass::Prepared(_),
        )
        | (
            BlackoutPhase::AwaitBlank | BlackoutPhase::Saving(_) | BlackoutPhase::Dispatched(_),
            WorkPass::Finished | WorkPass::Prepared(_),
        ) => RoomOpportunity::Withheld,
    }
}

fn begin(state: &mut BlackoutState, counts: Counts, surroundings: Surroundings) -> Vec<Request> {
    match offer(state, counts, surroundings.owners) {
        RoomOpportunity::Pass(grant) => grant.finish(state, surroundings.result),
        RoomOpportunity::Dispatched(handoff) => Vec::from([Request::DispatchExplosion(handoff)]),
        RoomOpportunity::Withheld => Vec::new(),
    }
}

fn grant(state: &BlackoutState, work: RoomWork, end: PassEnd) -> RoomOpportunity {
    let phase_marker = if state.timer.activity == TimerActivity::Active {
        Some(PassSprite::Countdown)
    } else {
        None
    };
    let transition_marker = if matches!(work, RoomWork::Locked(_)) {
        Some(PassSprite::StandingPicture)
    } else {
        None
    };
    let sprites = [phase_marker, transition_marker]
        .into_iter()
        .flatten()
        .collect();
    RoomOpportunity::Pass(RoomGrant {
        pass: RoomPass {
            work,
            sprites,
            play_frames: PLAY_FRAMES_PER_PASS,
            random_draws: RANDOM_DRAWS_PER_PASS,
        },
        end,
    })
}

fn locked_status_bar(counts: Counts, owners: CarriedOwners) -> LockedStatusBar {
    LockedStatusBar {
        mover: Mover::StationElevator,
        energy: owners.health.energy,
        frame: counts.status_bar_frames,
        finished: counts.finished,
        countdown: CountdownRuns::OnlyShows,
        ordinary: owners.ordinary_hud,
        supplies: owners.supplies,
        events: Vec::new(),
    }
}

const fn waited(wait: WaitPasses) -> BlackoutPhase {
    let Some(left) = wait.counted_down() else {
        return BlackoutPhase::Fade;
    };
    BlackoutPhase::Hold(left)
}

pub(crate) const PLATFORM_DIMS: FadeRow = FadeRow {
    way: Way::Darken,
    step: Levels::ONE,
    pace: Pace::EVERY_FRAME,
    at_end: AtEnd::Settles,
};

impl BlackoutState {
    fn complete_pass(
        &mut self,
        pass: &RoomPass,
        end: PassEnd,
        result: RoomPassResult,
    ) -> RoomFollowUp {
        let timer_sprites = if pass.sprites.contains(&PassSprite::Countdown) {
            result.picture.timer_sprites
        } else {
            Vec::new()
        };
        self.pass = WorkPass::Prepared(PreparedPicture { timer_sprites });
        match end {
            PassEnd::Shaft => self.reached(result.reach),
            PassEnd::Wait(wait) => {
                self.phase = waited(wait);
                RoomFollowUp::PassOnly
            }
            PassEnd::Dim => {
                self.dim();
                RoomFollowUp::PassOnly
            }
        }
    }

    fn reached(&mut self, reach: Reach) -> RoomFollowUp {
        let Reach::Reached(reached) = reach else {
            return RoomFollowUp::PassOnly;
        };
        let Ok(wait) = reached.wait(self.light) else {
            return RoomFollowUp::PassOnly;
        };
        self.timer.count_from(reached.countdown);
        self.phase = BlackoutPhase::Hold(wait);
        RoomFollowUp::LockPlayer
    }

    const fn dim(&mut self) {
        let faded = fade(self.light, FadeCount::ZERO, PLATFORM_DIMS);
        self.light = faded.light;
        if matches!(faded.progress, Progress::Done) {
            self.phase = BlackoutPhase::AwaitBlank;
        }
    }

    fn vertical_interval_ended(&mut self) -> Vec<Request> {
        match self.phase {
            BlackoutPhase::AwaitBlank => {
                let route = FlightRoute::ZebesFlight;
                self.phase = BlackoutPhase::Saving(route);
                Vec::from([
                    Request::DisableShaftInterrupts,
                    Request::PrepareSpriteOnly,
                    Request::CaptureEscapeSave(route),
                ])
            }
            BlackoutPhase::Shaft
            | BlackoutPhase::Hold(_)
            | BlackoutPhase::Fade
            | BlackoutPhase::Saving(_)
            | BlackoutPhase::Explosion(_)
            | BlackoutPhase::Dispatched(_) => Vec::new(),
        }
    }

    fn save_completed(&mut self) -> Vec<Request> {
        match self.phase {
            BlackoutPhase::Saving(route) => {
                self.shaft = ShaftStage::Cleared;
                self.timer.retire();
                self.phase = BlackoutPhase::Explosion(route);
                Vec::from([
                    Request::FinishSaveWrite,
                    Request::Music(MusicRequest::stop()),
                    Request::Effect(EffectOffer::usual(CueId::SamusSilence)),
                    Request::Effect(EffectOffer::usual(CueId::BackgroundSilence)),
                    Request::Effect(EffectOffer::new(
                        CueId::ContactSilence,
                        EffectOccasion::Blackout,
                    )),
                    Request::PrepareStationExplosion(route),
                ])
            }
            BlackoutPhase::Shaft
            | BlackoutPhase::Hold(_)
            | BlackoutPhase::Fade
            | BlackoutPhase::AwaitBlank
            | BlackoutPhase::Explosion(_)
            | BlackoutPhase::Dispatched(_) => Vec::new(),
        }
    }

    fn publish(&mut self, counts: &mut Counts) {
        match self.phase {
            BlackoutPhase::AwaitBlank | BlackoutPhase::Saving(_) => {}
            BlackoutPhase::Shaft
            | BlackoutPhase::Hold(_)
            | BlackoutPhase::Fade
            | BlackoutPhase::Explosion(_)
            | BlackoutPhase::Dispatched(_) => self.publish_prepared(counts),
        }
    }

    fn publish_prepared(&mut self, counts: &mut Counts) {
        if let WorkPass::Prepared(picture) = core::mem::replace(&mut self.pass, WorkPass::Finished)
        {
            self.published = BlackoutPicture {
                light: self.light,
                timer_sprites: picture.timer_sprites,
            };
            counts.published();
        }
    }

    fn dispatch(
        &mut self,
        finished: FinishedPasses,
        route: FlightRoute,
        language: Language,
    ) -> DepartureHandoff {
        self.phase = BlackoutPhase::Dispatched(route);
        DepartureHandoff {
            finished,
            subtitles: subtitles(language),
            destination: destination(route),
            sprites: self.published.timer_sprites.clone(),
        }
    }
}

impl Counts {
    const fn published(&mut self) {
        self.finished = self.finished.counted_up();
        self.status_bar_frames = self.status_bar_frames.counted_up();
    }
}

const fn subtitles(language: Language) -> SubtitleChoice {
    match language {
        Language::English => SubtitleChoice::EnglishOnly,
        Language::Japanese => SubtitleChoice::WithJapanese,
    }
}

const fn destination(route: FlightRoute) -> NamedStart {
    match route {
        FlightRoute::ZebesFlight => NamedStart::LandingSite,
    }
}

impl BlackoutTimer {
    pub(crate) const fn count_from(&mut self, time: TimerCentiseconds) {
        self.time = time;
    }

    pub(crate) const fn retire(&mut self) {
        self.activity = TimerActivity::Retired;
    }
}
