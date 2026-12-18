use crate::zebes::content::SubtitleChoice;
use render::Palette;
use render::light::{AtEnd, FadeRow, Levels, Pace, Progress, Way};
use rooms::NamedStart;
use serde::{Deserialize, Serialize};
use sound::MusicRequest;
use types::options::Language;
use types::supplies::Supplies;

use crate::blackout::entry::ElevatorReach;
use crate::blackout::hud::{CountdownRuns, Health, LockedStatusBar, Mover, OrdinaryHudInputs};
use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, FinishedPasses, FlightRoute, PreparedPicture,
    ShaftStage, TimerActivity, TimerSprite, WaitPasses, WorkPass,
};
use crate::fading::fades_without_count;
use crate::music::MUSIC_STOPS;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    NotReached,
    Reached(ElevatorReach),
}

/// What a granted room pass produced: whether she reached the elevator, and its picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPassResult {
    pub reach: Reach,
    pub picture: PreparedPicture,
}

/// The carried owners' current values a room opportunity reads before its pass runs.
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
    Published(Box<Palette>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundChannel {
    One,
    Two,
    Three,
}

pub const SILENCED_CHANNELS: &[SoundChannel] =
    &[SoundChannel::One, SoundChannel::Two, SoundChannel::Three];

pub const PLAY_FRAMES_PER_PASS: u8 = 1;

pub const RANDOM_DRAWS_PER_PASS: u8 = 1;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomWork {
    Ordinary,
    Locked(LockedStatusBar),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    pub colours: Palette,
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
    Silence(SoundChannel),
    PrepareStationExplosion(FlightRoute),
    DispatchExplosion(Box<DepartureHandoff>),
}

pub fn advance(state: &mut BlackoutState, cut: BlackoutCut) -> Vec<Request> {
    match cut {
        BlackoutCut::Begin(surroundings) => begin(state, surroundings),
        BlackoutCut::Continue => Vec::new(),
        BlackoutCut::VerticalIntervalEnded => vertical_interval_ended(state),
        BlackoutCut::SaveCompleted => save_completed(state),
        BlackoutCut::Published(colours) => {
            publish(state, *colours);
            Vec::new()
        }
    }
}

/// What a cut that begins new work offers the scene's room supplier.
#[must_use]
pub enum RoomOpportunity<'scene> {
    Pass(RoomGrant<'scene>),
    Dispatched(Box<DepartureHandoff>),
    Withheld,
}

/// How a granted pass ends the scene's work for that pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PassEnd {
    Shaft,
    Wait(WaitPasses),
    Dim,
}

/// `RoomPassExchange`: one granted room pass, described before it runs. It holds the scene until
/// its own result completes it, so no other offer, save or publication comes between.
#[must_use]
pub struct RoomGrant<'scene> {
    scene: &'scene mut BlackoutState,
    pass: RoomPass,
    end: PassEnd,
}

impl RoomGrant<'_> {
    #[must_use]
    pub const fn pass(&self) -> &RoomPass {
        &self.pass
    }

    /// `PlatformWait`: the pass's picture stays prepared until publication, and a locked pass
    /// ends with the wait or the dimming.
    #[must_use]
    pub fn complete(self, result: RoomPassResult) -> Vec<Request> {
        self.scene.pass = WorkPass::Prepared(result.picture);
        match self.end {
            PassEnd::Shaft => reached(self.scene, result.reach),
            PassEnd::Wait(wait) => {
                self.scene.phase = waited(wait);
                Vec::new()
            }
            PassEnd::Dim => {
                dim(self.scene);
                Vec::new()
            }
        }
    }
}

/// `CutsMakeWork`: a cut that begins new work grants a room pass, dispatches the explosion or
/// does nothing.
pub fn offer(state: &mut BlackoutState, owners: CarriedOwners) -> RoomOpportunity<'_> {
    match (state.phase, &state.pass) {
        (BlackoutPhase::Shaft, WorkPass::Finished) => {
            grant(state, RoomWork::Ordinary, PassEnd::Shaft)
        }
        (BlackoutPhase::Hold(wait), WorkPass::Finished) => {
            let bar = locked_status_bar(state, owners);
            grant(state, RoomWork::Locked(bar), PassEnd::Wait(wait))
        }
        (BlackoutPhase::Fade, WorkPass::Finished) => {
            let bar = locked_status_bar(state, owners);
            grant(state, RoomWork::Locked(bar), PassEnd::Dim)
        }
        (BlackoutPhase::Explosion(route), WorkPass::Finished) => {
            RoomOpportunity::Dispatched(dispatch(state, route, owners.language))
        }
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

fn begin(state: &mut BlackoutState, surroundings: Surroundings) -> Vec<Request> {
    match offer(state, surroundings.owners) {
        RoomOpportunity::Pass(grant) => {
            let mut requests = vec![Request::RoomPass(grant.pass().clone())];
            requests.extend(grant.complete(surroundings.result));
            requests
        }
        RoomOpportunity::Dispatched(handoff) => vec![Request::DispatchExplosion(handoff)],
        RoomOpportunity::Withheld => Vec::new(),
    }
}

/// `LockedRoomPass`: the countdown is drawn while it is active, her standing picture after it on
/// a locked pass.
fn grant(state: &mut BlackoutState, work: RoomWork, end: PassEnd) -> RoomOpportunity<'_> {
    let mut sprites = Vec::new();
    if state.timer.activity == TimerActivity::Active {
        sprites.push(PassSprite::Countdown);
    }
    if matches!(work, RoomWork::Locked(_)) {
        sprites.push(PassSprite::StandingPicture);
    }
    RoomOpportunity::Pass(RoomGrant {
        scene: state,
        pass: RoomPass {
            work,
            sprites,
            play_frames: PLAY_FRAMES_PER_PASS,
            random_draws: RANDOM_DRAWS_PER_PASS,
        },
        end,
    })
}

/// `ElevatorStopsSamus`: an ordinary pass's reach admits the wait through `AdmitElevatorWork`.
fn reached(state: &mut BlackoutState, reach: Reach) -> Vec<Request> {
    let Reach::Reached(reach) = reach else {
        return Vec::new();
    };
    let Some(wait) = reach.wait(state.light) else {
        return Vec::new();
    };
    state.timer.time = reach.countdown;
    state.phase = BlackoutPhase::Hold(wait);
    vec![Request::StandAndLock]
}

/// `LockedStatusBar`: the elevator holds her and the countdown only shows.
fn locked_status_bar(state: &BlackoutState, owners: CarriedOwners) -> LockedStatusBar {
    LockedStatusBar {
        mover: Mover::StationElevator,
        energy: owners.health.energy,
        frame: state.status_bar_frames,
        finished: state.finished,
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

pub const PLATFORM_DIMS: FadeRow = FadeRow {
    way: Way::Darken,
    step: Levels::ONE,
    pace: Pace::EVERY_FRAME,
    at_end: AtEnd::Settles,
};

const fn dim(state: &mut BlackoutState) {
    if matches!(
        fades_without_count(&mut state.light, PLATFORM_DIMS),
        Progress::Done
    ) {
        state.phase = BlackoutPhase::AwaitBlank;
    }
}

fn vertical_interval_ended(state: &mut BlackoutState) -> Vec<Request> {
    match state.phase {
        BlackoutPhase::AwaitBlank => {
            let route = FlightRoute::ZebesFlight;
            state.phase = BlackoutPhase::Saving(route);
            vec![
                Request::DisableShaftInterrupts,
                Request::PrepareSpriteOnly,
                Request::CaptureEscapeSave(route),
            ]
        }
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::Saving(_)
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => Vec::new(),
    }
}

fn save_completed(state: &mut BlackoutState) -> Vec<Request> {
    match state.phase {
        BlackoutPhase::Saving(route) => {
            state.shaft = ShaftStage::Cleared;
            state.timer.activity = TimerActivity::Retired;
            state.phase = BlackoutPhase::Explosion(route);
            let mut requests = vec![Request::FinishSaveWrite, Request::Music(MUSIC_STOPS)];
            requests.extend(SILENCED_CHANNELS.iter().copied().map(Request::Silence));
            requests.push(Request::PrepareStationExplosion(route));
            requests
        }
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::AwaitBlank
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => Vec::new(),
    }
}

fn publish(state: &mut BlackoutState, colours: Palette) {
    match state.phase {
        BlackoutPhase::AwaitBlank | BlackoutPhase::Saving(_) => {}
        BlackoutPhase::Shaft
        | BlackoutPhase::Hold(_)
        | BlackoutPhase::Fade
        | BlackoutPhase::Explosion(_)
        | BlackoutPhase::Dispatched(_) => {
            if let WorkPass::Prepared(picture) =
                core::mem::replace(&mut state.pass, WorkPass::Finished)
            {
                state.published = BlackoutPicture {
                    light: state.light,
                    timer_sprites: picture.timer_sprites,
                    colours,
                };
                state.finished = state.finished.counted_up();
                state.status_bar_frames = state.status_bar_frames.counted_up();
            }
        }
    }
}

fn dispatch(
    state: &mut BlackoutState,
    route: FlightRoute,
    language: Language,
) -> Box<DepartureHandoff> {
    state.phase = BlackoutPhase::Dispatched(route);
    Box::new(DepartureHandoff {
        finished: state.finished,
        subtitles: subtitles(language),
        destination: destination(route),
        sprites: state.published.timer_sprites.clone(),
        colours: state.published.colours.clone(),
    })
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
