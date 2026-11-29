//! The scene, one cut at a time: what each cut changes in the State and what the scene asks of
//! the other parts of the game.

use types::Palette;
use types::ceres_blackout::{
    BlackoutLight, BlackoutPhase, BlackoutState, CarriedRun, CountdownRuns, FlightRoute, Health,
    Mover, OrdinaryHudInputs, PreparedPicture, PublishedPicture, ShaftStage, StatusBarInputs,
    TimerActivity, TimerCentiseconds, TimerSprite, WaitPasses, WorkPass,
};
use types::landing_load::Destination;
use types::options::Language;
use types::zebes::SubtitleChoice;

/// Whether a pass of ordinary shaft work reports that Samus reached the elevator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// No report: she has not reached it this pass.
    NotReached,
    /// She reached it, after her movement and the room's drawing; the escape timer shows the
    /// time that pass left it at.
    Reached(TimerCentiseconds),
}

/// What the other parts of the game hold as a cut begins new work. The scene reads each part
/// only on the cuts that need it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Surroundings {
    /// What this cut's ordinary shaft work reports; read only during ordinary shaft work.
    pub reach: Reach,
    /// The escape timer's sprites as its owner draws them this cut.
    pub timer_sprites: Vec<TimerSprite>,
    /// Her energy and its capacity now.
    pub health: Health,
    /// The HUD inputs the last ordinary frame left.
    pub ordinary_hud: OrdinaryHudInputs,
    /// The chosen language.
    pub language: Language,
}

/// A part of a cut the scheduler supplies, in the order it happens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cut {
    /// The cut begins new work; the scene decides what it does.
    Begin(Surroundings),
    /// The cut continues unfinished work.
    Continue,
    /// A vertical interval ended: the safe moment for the handoff's display work.
    VerticalIntervalEnded,
    /// The cartridge's write of the save completed.
    SaveCompleted,
    /// The display published at the end of the cut, with the colours it now shows.
    Published(Box<Palette>),
}

/// A number of work intervals, which a request waits before it acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkIntervals(pub u8);

/// Spec: `DepartureHandoff`. The music stops after 8 work intervals.
pub const MUSIC_STOP_DELAY: WorkIntervals = WorkIntervals(8);

/// One of the sound channels a silence goes to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundChannel {
    /// The first sound channel.
    One,
    /// The second sound channel.
    Two,
    /// The third sound channel.
    Three,
}

/// Spec: `DepartureHandoff`. One silence on each of the three sound channels, in this order.
pub const SILENCED_CHANNELS: &[SoundChannel] =
    &[SoundChannel::One, SoundChannel::Two, SoundChannel::Three];

/// Spec: `LockedRoomPass`. Each room pass counts one frame of elapsed play time.
pub const PLAY_FRAMES_PER_PASS: u8 = 1;

/// Spec: `LockedRoomPass`. Each room pass advances the random sequence once.
pub const RANDOM_DRAWS_PER_PASS: u8 = 1;

/// Which room work a pass runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RoomWork {
    /// Ordinary shaft work: ordinary play draws her and the status bar.
    Ordinary,
    /// Spec: `PlatformWait`. The locked room: its shaft, actors, weapon updates, game clock and
    /// shake, keeping the drawing it prepares and the state it leaves; the status bar is drawn
    /// from these inputs (`LockedStatusBar`).
    Locked(StatusBarInputs),
}

/// A sprite the scene places on a room pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassSprite {
    /// The escape countdown's sprites, as the timer's owner draws them.
    Countdown,
    /// Samus's standing picture, as her appearance owner supplies it.
    StandingPicture,
}

/// Spec: `LockedRoomPass`. One room pass: the work it runs, what it counts and draws, and what it
/// shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomPass {
    /// The room work it runs.
    pub work: RoomWork,
    /// The sprites the scene places, in drawing order.
    pub sprites: Vec<PassSprite>,
    /// The frames of elapsed play time the game clock counts.
    pub play_frames: u8,
    /// The times the random sequence advances.
    pub random_draws: u8,
}

impl RoomPass {
    /// Spec: `LockedRoomPass`. Whether the escape countdown counts this pass or is only shown:
    /// ordinary shaft work counts it, and a locked pass shows it as the status bar's inputs say.
    #[must_use]
    pub const fn countdown(&self) -> CountdownRuns {
        match &self.work {
            RoomWork::Ordinary => CountdownRuns::Counts,
            RoomWork::Locked(bar) => bar.countdown,
        }
    }
}

/// What the scene asks of the other parts of the game, in the order it asks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// Spec: `LockedRoomPass`. Run this room pass.
    RoomPass(RoomPass),
    /// Spec: `ElevatorStopsSamus`. Samus's movement and appearance give her a standing pose with
    /// her current facing, cancel a pending pose change and lock her.
    StandAndLock,
    /// Spec: `DepartureHandoff`. Shut off the shaft's interrupt and raster work.
    DisableShaftInterrupts,
    /// Spec: `DepartureHandoff`. Prepare the gameplay display mode with only sprites on its
    /// primary image, colour blending and window masking off.
    PrepareSpriteOnly,
    /// Spec: `DepartureHandoff`. Save files capture the active file for this route from the
    /// live Ceres area and station, with her actual energy and elapsed play time, and write it.
    CaptureEscapeSave(FlightRoute),
    /// Spec: `CutsMakeWork`. Save files finish the cartridge's write; the scene takes the
    /// completion.
    FinishSaveWrite,
    /// Spec: `DepartureHandoff`. Audio stops the music after this delay.
    StopMusic(WorkIntervals),
    /// Spec: `DepartureHandoff`. Audio silences this sound channel.
    Silence(SoundChannel),
    /// Spec: `DepartureHandoff`. The station explosion is pending, with its destination.
    PrepareStationExplosion(FlightRoute),
    /// Spec: `DepartureHandoff`. The pending explosion takes the scene, this cut as its first,
    /// with the run it carries.
    DispatchExplosion(Box<CarriedRun>),
}

/// The scene's answer to one part of a cut: the State it leaves and the requests it makes, in
/// order.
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

/// Spec: `CutsMakeWork`. A cut that begins new work runs one room pass while the shaft runs,
/// during the wait or while dimming, once the previous pass is published; offers the pending
/// explosion its turn once the final room picture is published; and otherwise does nothing,
/// asking nothing of the clocks or the random sequence.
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
            dispatch(state, route, &surroundings)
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

/// Spec: `LockedRoomPass`. A room pass prepares its picture and places its sprites: the
/// countdown while the timer is active, then, on a locked pass, her standing picture, so the
/// timer covers her where they overlap. Every pass counts one frame of play time and draws one
/// random number.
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

/// Spec: `ElevatorStopsSamus`. Ordinary shaft work runs its pass; a reach it reports stops her,
/// freezes the countdown at the time the pass left it and starts the whole wait, the light held
/// where it is. Without a reach the wait isn't started.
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

/// Spec: `PlatformWait`, `LockedStatusBar`. A wait or dimming pass runs the locked room and draws
/// the status bar as the elevator holds her: her energy now, the frame count and finished passes
/// as the pass begins, the countdown only shown, the rest as the last ordinary frame left it and
/// no HUD events. A reach reported on such a pass is not read.
fn locked_pass(state: &mut BlackoutState, surroundings: Surroundings) -> Vec<Request> {
    let bar = StatusBarInputs {
        mover: Mover::StationElevator,
        energy: surroundings.health.energy,
        frame: state.status_bar_frames,
        finished: state.finished,
        countdown: CountdownRuns::OnlyShows,
        ordinary: surroundings.ordinary_hud,
        events: Vec::new(),
    };
    let pass = room_pass(state, RoomWork::Locked(bar), surroundings.timer_sprites);
    vec![Request::RoomPass(pass)]
}

/// Spec: `PlatformWait`. A waiting pass takes one pass off the wait; at zero the light begins
/// to dim, one level each following pass with no delay between steps, and this pass leaves it
/// alone.
fn waited(wait: WaitPasses) -> BlackoutPhase {
    wait.counted_down()
        .map_or(BlackoutPhase::Fade, BlackoutPhase::Hold)
}

/// Spec: `PlatformWait`. A dimming pass lowers the light one level; from level 1 it forces
/// blank and suspends the pass after its room work, to wait for the end of a vertical interval.
const fn dim(state: &mut BlackoutState) {
    state.light = dimmer(state.light);
    if matches!(state.light, BlackoutLight::ForcedBlank) {
        state.phase = BlackoutPhase::AwaitBlank;
    }
}

/// Spec: `PlatformWait`. One level down; from level 1 the light is forced blank.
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

/// Spec: `DepartureHandoff`. At the end of the vertical interval the blank waits for, the shaft's
/// interrupt work stops, the sprite-only display is prepared and the save for the Zebes flight
/// begins. The suspended pass keeps its picture and the earlier publication. At any other time
/// the end of the interval changes nothing (`CutsMakeWork`).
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

/// Spec: `CutsMakeWork`, `DepartureHandoff`. A completion while saving finishes the cartridge's
/// write, clears the shaft's stage and retires the timer, its digits kept; the prepared picture,
/// timer sprites included, stays for the publication. The music stops, each sound channel is
/// silenced, and the explosion is pending with its route. A completion at any other time does
/// nothing.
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

/// Spec: `CutsMakeWork`, `DepartureHandoff`. The display publishes a prepared pass: the light the
/// scene intends, the picture the pass drew and the colours it shows, counting one finished pass
/// and one more status bar frame. While the pass is suspended for the blank or the save, or with
/// no pass unpublished, the publication changes nothing.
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

/// Spec: `DepartureHandoff`. The pending explosion is dispatched once, and carries the finished
/// passes, her Health with its capacity, the subtitle choice, the route's destination and the
/// sprites and colours last published.
fn dispatch(
    state: &mut BlackoutState,
    route: FlightRoute,
    surroundings: &Surroundings,
) -> Vec<Request> {
    state.phase = BlackoutPhase::Dispatched(route);
    vec![Request::DispatchExplosion(Box::new(CarriedRun {
        finished: state.finished,
        health: surroundings.health,
        subtitles: subtitles(surroundings.language),
        destination: destination(route),
        sprites: state.published.timer_sprites.clone(),
        colours: state.published.colours.clone(),
    }))]
}

/// Spec: `DepartureHandoff`. Japanese subtitles when the language is Japanese.
const fn subtitles(language: Language) -> SubtitleChoice {
    match language {
        Language::English => SubtitleChoice::EnglishOnly,
        Language::Japanese => SubtitleChoice::WithJapanese,
    }
}

/// Spec: `DepartureHandoff`. The Zebes flight route sends the explosion to the Landing Site.
const fn destination(route: FlightRoute) -> Destination {
    match route {
        FlightRoute::ZebesFlight => Destination::LandingSite,
    }
}
