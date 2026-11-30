use serde::{Deserialize, Serialize};
use types::Palette;
use types::ceres_blackout::FinishedPasses;
use types::landing_load::Destination;
use types::options::Language;
use types::supplies::Supplies;
use types::zebes::SubtitleChoice;

use crate::hud::{CountdownRuns, Health, LockedStatusBar, Mover, OrdinaryHudInputs};
use crate::state::{
    BlackoutLight, BlackoutPhase, BlackoutState, FlightRoute, PreparedPicture, PublishedPicture,
    ShaftStage, TimerActivity, TimerCentiseconds, TimerSprite, WaitPasses, WorkPass,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    NotReached,
    Reached(TimerCentiseconds),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surroundings {
    pub reach: Reach,
    pub timer_sprites: Vec<TimerSprite>,
    pub health: Health,
    pub supplies: Supplies,
    pub ordinary_hud: OrdinaryHudInputs,
    pub language: Language,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    Begin(Surroundings),
    Continue,
    VerticalIntervalEnded,
    SaveCompleted,
    Published(Box<Palette>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkIntervals(pub u8);

pub const MUSIC_STOP_DELAY: WorkIntervals = WorkIntervals(8);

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

/// The published scene inputs for the explosion. The run retains Health and Progress.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DepartureHandoff {
    pub finished: FinishedPasses,
    pub subtitles: SubtitleChoice,
    pub destination: Destination,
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
    StopMusic(WorkIntervals),
    Silence(SoundChannel),
    PrepareStationExplosion(FlightRoute),
    DispatchExplosion(Box<DepartureHandoff>),
}

pub fn advance(state: &mut BlackoutState, cut: Cut) -> Vec<Request> {
    match cut {
        Cut::Begin(surroundings) => begin(state, surroundings),
        Cut::Continue => Vec::new(),
        Cut::VerticalIntervalEnded => vertical_interval_ended(state),
        Cut::SaveCompleted => save_completed(state),
        Cut::Published(colours) => {
            publish(state, *colours);
            Vec::new()
        }
    }
}

fn begin(state: &mut BlackoutState, surroundings: Surroundings) -> Vec<Request> {
    match (state.phase, &state.pass) {
        (BlackoutPhase::Shaft, WorkPass::Finished) => shaft_pass(state, surroundings),
        (BlackoutPhase::Hold(wait), WorkPass::Finished) => {
            let requests = locked_pass(state, surroundings);
            state.phase = waited(wait);
            requests
        }
        (BlackoutPhase::Fade, WorkPass::Finished) => {
            let requests = locked_pass(state, surroundings);
            dim(state);
            requests
        }
        (BlackoutPhase::Explosion(route), WorkPass::Finished) => {
            dispatch(state, route, surroundings.language)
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
        ) => Vec::new(),
    }
}

fn room_pass(
    state: &mut BlackoutState,
    work: RoomWork,
    timer_sprites: Vec<TimerSprite>,
) -> RoomPass {
    let timer_drawn = state.timer.activity == TimerActivity::Active;
    let countdown = timer_drawn.then_some(PassSprite::Countdown);
    let standing = matches!(work, RoomWork::Locked(_)).then_some(PassSprite::StandingPicture);
    state.pass = WorkPass::Prepared(PreparedPicture {
        timer_sprites: if timer_drawn {
            timer_sprites
        } else {
            Vec::new()
        },
    });
    RoomPass {
        work,
        sprites: countdown.into_iter().chain(standing).collect(),
        play_frames: PLAY_FRAMES_PER_PASS,
        random_draws: RANDOM_DRAWS_PER_PASS,
    }
}

fn shaft_pass(state: &mut BlackoutState, surroundings: Surroundings) -> Vec<Request> {
    let pass = room_pass(state, RoomWork::Ordinary, surroundings.timer_sprites);
    let mut requests = vec![Request::RoomPass(pass)];
    if let Reach::Reached(time) = surroundings.reach {
        state.timer.time = time;
        state.phase = BlackoutPhase::Hold(WaitPasses::WHOLE);
        requests.push(Request::StandAndLock);
    }
    requests
}

fn locked_pass(state: &mut BlackoutState, surroundings: Surroundings) -> Vec<Request> {
    let bar = LockedStatusBar {
        mover: Mover::StationElevator,
        energy: surroundings.health.energy,
        frame: state.status_bar_frames,
        finished: state.finished,
        countdown: CountdownRuns::OnlyShows,
        ordinary: surroundings.ordinary_hud,
        supplies: surroundings.supplies,
        events: Vec::new(),
    };
    let pass = room_pass(state, RoomWork::Locked(bar), surroundings.timer_sprites);
    vec![Request::RoomPass(pass)]
}

fn waited(wait: WaitPasses) -> BlackoutPhase {
    wait.counted_down()
        .map_or(BlackoutPhase::Fade, BlackoutPhase::Hold)
}

const fn dim(state: &mut BlackoutState) {
    state.light = dimmer(state.light);
    if matches!(state.light, BlackoutLight::ForcedBlank) {
        state.phase = BlackoutPhase::AwaitBlank;
    }
}

const fn dimmer(light: BlackoutLight) -> BlackoutLight {
    let lowered = match light {
        BlackoutLight::Lit(level) => level.lower(),
        BlackoutLight::ForcedBlank => None,
    };
    match lowered {
        Some(level) => BlackoutLight::Lit(level),
        None => BlackoutLight::ForcedBlank,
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
            let mut requests = vec![
                Request::FinishSaveWrite,
                Request::StopMusic(MUSIC_STOP_DELAY),
            ];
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
                state.published = PublishedPicture {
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

fn dispatch(state: &mut BlackoutState, route: FlightRoute, language: Language) -> Vec<Request> {
    state.phase = BlackoutPhase::Dispatched(route);
    vec![Request::DispatchExplosion(Box::new(DepartureHandoff {
        finished: state.finished,
        subtitles: subtitles(language),
        destination: destination(route),
        sprites: state.published.timer_sprites.clone(),
        colours: state.published.colours.clone(),
    }))]
}

const fn subtitles(language: Language) -> SubtitleChoice {
    match language {
        Language::English => SubtitleChoice::EnglishOnly,
        Language::Japanese => SubtitleChoice::WithJapanese,
    }
}

const fn destination(route: FlightRoute) -> Destination {
    match route {
        FlightRoute::ZebesFlight => Destination::LandingSite,
    }
}
