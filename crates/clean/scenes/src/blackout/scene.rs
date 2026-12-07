use crate::zebes::content::SubtitleChoice;
use render::Palette;
use render::light::{AtEnd, FadeCount, FadeRow, Levels, Pace, Progress, Way, fade};
use serde::{Deserialize, Serialize};
use types::ceres_blackout::FinishedPasses;
use types::landing_load::Destination;
use types::options::Language;
use types::supplies::Supplies;

use crate::blackout::hud::{CountdownRuns, Health, LockedStatusBar, Mover, OrdinaryHudInputs};
use crate::blackout::state::{
    BlackoutPhase, BlackoutPicture, BlackoutState, FlightRoute, PreparedPicture, ShaftStage,
    TimerActivity, TimerCentiseconds, TimerSprite, WaitPasses, WorkPass,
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
pub enum BlackoutCut {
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

pub const PLATFORM_DIMS: FadeRow = FadeRow {
    way: Way::Darken,
    step: Levels::ONE,
    pace: Pace::EVERY_FRAME,
    at_end: AtEnd::Settles,
};

const fn dim(state: &mut BlackoutState) {
    let faded = fade(state.light, FadeCount::ZERO, PLATFORM_DIMS);
    state.light = faded.light;
    if matches!(faded.progress, Progress::Done) {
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
