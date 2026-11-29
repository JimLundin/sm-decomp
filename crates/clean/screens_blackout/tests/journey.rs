//! The whole scene on invented data: from the reach at the elevator to the explosion's dispatch,
//! with interrupted cuts that must complete their turn once.

#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use screens_blackout::{
    Cut, MUSIC_STOP_DELAY, PassSprite, Reach, Request, RoomPass, RoomWork, SoundChannel,
    Surroundings, advance,
};
use types::ceres_blackout::{
    BlackoutLevel, BlackoutLight, BlackoutPhase, BlackoutState, BlackoutTimer, CountdownRuns,
    FinishedPasses, FlightRoute, Health, OrdinaryHudInputs, PublishedPicture, RoomName, ShaftStage,
    StatusBarFrames, StatusBarStock, TimerActivity, TimerCentiseconds, TimerSprite, WaitPasses,
    WorkPass,
};
use types::landing_load::Destination;
use types::options::Language;
use types::save_files::{ExploredCells, ReserveMode, Supply};
use types::zebes::SubtitleChoice;
use types::{Colour, Facing, PALETTE_SLOTS, Pair, Palette, WholeEnergy};

/// No request at all.
const NOTHING: [Request; 0] = [];

/// Invented timer sprites, drawn on every pass.
fn timer_sprites() -> Vec<TimerSprite> {
    vec![TimerSprite(7), TimerSprite(3), TimerSprite(9)]
}

/// Invented colours, every slot one colour.
fn colours(bits: u16) -> Palette {
    Palette([Colour::new(bits).unwrap(); PALETTE_SLOTS])
}

fn ordinary_hud() -> OrdinaryHudInputs {
    OrdinaryHudInputs {
        capacity: WholeEnergy::new(199).unwrap(),
        reserve: WholeEnergy::new(20).unwrap(),
        reserve_mode: ReserveMode::Automatic,
        ammunition: EnumMap::from_fn(|_| Supply {
            current: 5,
            maximum: 10,
        }),
        stock: StatusBarStock(2),
        facing: Facing::Left,
        position: Pair {
            x: Wrapping(128),
            y: Wrapping(180),
        },
        room: RoomName("Invented shaft".to_owned()),
        map: ExploredCells::zeroed(),
        mini_map_runs: true,
        mini_map_off: false,
    }
}

fn begin(reach: Reach) -> Cut {
    Cut::Begin(Surroundings {
        reach,
        timer_sprites: timer_sprites(),
        health: Health {
            energy: WholeEnergy::new(42).unwrap(),
            capacity: WholeEnergy::new(199).unwrap(),
        },
        ordinary_hud: ordinary_hud(),
        language: Language::Japanese,
    })
}

fn published(bits: u16) -> Cut {
    Cut::Published(Box::new(colours(bits)))
}

fn in_shaft() -> BlackoutState {
    BlackoutState {
        phase: BlackoutPhase::Shaft,
        light: BlackoutLight::Lit(BlackoutLevel::new(5).unwrap()),
        published: PublishedPicture {
            light: BlackoutLight::Lit(BlackoutLevel::new(5).unwrap()),
            timer_sprites: Vec::new(),
            colours: colours(0),
        },
        pass: WorkPass::Finished,
        timer: BlackoutTimer {
            time: TimerCentiseconds(5_000),
            activity: TimerActivity::Active,
        },
        shaft: ShaftStage::Rotating,
        finished: FinishedPasses(100),
        status_bar_frames: StatusBarFrames(250),
    }
}

/// One whole pass: the cut's new work, then its publication.
fn whole_pass(state: &mut BlackoutState, reach: Reach) -> Vec<Request> {
    let mut requests = advance(state, begin(reach));
    requests.extend(advance(state, published(1)));
    requests
}

/// The room pass a cut ran.
fn only_pass(requests: &[Request]) -> &RoomPass {
    match requests.first() {
        Some(Request::RoomPass(pass)) => pass,
        other => panic!("no room pass: {other:?}"),
    }
}

#[test]
fn the_scene_runs_from_the_reach_to_the_dispatch() {
    let mut state = in_shaft();
    let ordinary = whole_pass(&mut state, Reach::NotReached);
    assert_eq!(ordinary.len(), 1);
    assert_eq!(only_pass(&ordinary).work, RoomWork::Ordinary);
    assert_eq!(only_pass(&ordinary).countdown(), CountdownRuns::Counts);
    let reached = whole_pass(&mut state, Reach::Reached(TimerCentiseconds(4_990)));
    assert_eq!(reached.get(1), Some(&Request::StandAndLock));
    assert_eq!(state.phase, BlackoutPhase::Hold(WaitPasses::WHOLE));
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));

    for _ in 0..WaitPasses::WHOLE.get() {
        let requests = whole_pass(&mut state, Reach::Reached(TimerCentiseconds(1)));
        let pass = only_pass(&requests);
        assert_eq!(requests.len(), 1);
        assert_eq!(pass.countdown(), CountdownRuns::OnlyShows);
        assert_eq!(
            pass.sprites,
            vec![PassSprite::Countdown, PassSprite::StandingPicture]
        );
    }
    assert_eq!(state.phase, BlackoutPhase::Fade);
    assert_eq!(
        state.light,
        BlackoutLight::Lit(BlackoutLevel::new(5).unwrap())
    );
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));
    assert_eq!(state.finished, FinishedPasses(162));
    assert_eq!(state.status_bar_frames, StatusBarFrames(56));

    for _ in 0..4 {
        whole_pass(&mut state, Reach::NotReached);
    }
    assert_eq!(
        state.light,
        BlackoutLight::Lit(BlackoutLevel::new(1).unwrap())
    );
    let before_blank = state.finished;

    let blank = advance(&mut state, begin(Reach::NotReached));
    assert!(matches!(only_pass(&blank).work, RoomWork::Locked(_)));
    assert_eq!(state.phase, BlackoutPhase::AwaitBlank);
    assert_eq!(state.light, BlackoutLight::ForcedBlank);
    for held in [Cut::Continue, published(2), begin(Reach::NotReached)] {
        assert_eq!(advance(&mut state, held), NOTHING);
    }
    assert_eq!(state.finished, before_blank);
    assert_eq!(
        state.published.light,
        BlackoutLight::Lit(BlackoutLevel::new(1).unwrap())
    );

    let route = FlightRoute::ZebesFlight;
    assert_eq!(
        advance(&mut state, Cut::VerticalIntervalEnded),
        vec![
            Request::DisableShaftInterrupts,
            Request::PrepareSpriteOnly,
            Request::CaptureEscapeSave(route),
        ]
    );
    assert_eq!(advance(&mut state, Cut::Continue), NOTHING);
    assert_eq!(advance(&mut state, begin(Reach::NotReached)), NOTHING);
    assert_eq!(
        advance(&mut state, Cut::SaveCompleted),
        vec![
            Request::FinishSaveWrite,
            Request::StopMusic(MUSIC_STOP_DELAY),
            Request::Silence(SoundChannel::One),
            Request::Silence(SoundChannel::Two),
            Request::Silence(SoundChannel::Three),
            Request::PrepareStationExplosion(route),
        ]
    );
    assert_eq!(state.timer.activity, TimerActivity::Retired);
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));
    assert_eq!(state.shaft, ShaftStage::Cleared);
    assert_eq!(advance(&mut state, begin(Reach::NotReached)), NOTHING);

    assert_eq!(advance(&mut state, published(3)), NOTHING);
    assert_eq!(state.finished, before_blank.counted_up());
    assert_eq!(state.published.light, BlackoutLight::ForcedBlank);
    assert_eq!(state.published.timer_sprites, timer_sprites());
    assert_eq!(advance(&mut state, published(4)), NOTHING);
    assert_eq!(state.finished, before_blank.counted_up());

    let dispatch = advance(&mut state, begin(Reach::NotReached));
    let Some(Request::DispatchExplosion(run)) = dispatch.first() else {
        panic!("no dispatch: {dispatch:?}");
    };
    assert_eq!(run.finished, before_blank.counted_up());
    assert_eq!(run.subtitles, SubtitleChoice::WithJapanese);
    assert_eq!(run.destination, Destination::LandingSite);
    assert_eq!(run.sprites, timer_sprites());
    assert_eq!(run.colours, colours(3));
    assert_eq!(advance(&mut state, begin(Reach::NotReached)), NOTHING);
    assert_eq!(state.phase, BlackoutPhase::Dispatched(route));
}

#[test]
fn a_prepared_wait_pass_survives_a_restore() {
    let mut state = in_shaft();
    state.phase = BlackoutPhase::Hold(WaitPasses::new(2).unwrap());
    advance(&mut state, begin(Reach::NotReached));
    let saved = toml::to_string(&state).unwrap();
    let mut restored: BlackoutState = toml::from_str(&saved).unwrap();
    assert_eq!(restored, state);
    advance(&mut restored, published(1));
    assert_eq!(restored.published.timer_sprites, timer_sprites());
    assert_eq!(restored.finished, FinishedPasses(101));
}

#[test]
fn out_of_range_values_are_refused() {
    assert!(WaitPasses::new(0).is_none());
    assert!(WaitPasses::new(61).is_none());
    assert!(BlackoutLevel::new(0).is_none());
    assert!(BlackoutLevel::new(16).is_none());
    assert!(toml::from_str::<BlackoutState>("x").is_err());
}
