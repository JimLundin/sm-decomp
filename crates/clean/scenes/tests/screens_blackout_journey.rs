#![cfg(test)]

use core::num::Wrapping;

use enum_map::EnumMap;
use render::light::{Level, ScreenLight};
use scenes::blackout::{
    AdmissionFault, BlackoutCut, BlackoutPhase, BlackoutPicture, BlackoutState, BlackoutTimer,
    CarriedOwners, CountdownRuns, Counts, DepartureHandoff, ElevatorEntry, ElevatorReach,
    FinishedPasses, FlightRoute, Health, OrdinaryHudInputs, PassSprite, PreparedPicture, Reach,
    Request, RoomName, RoomOpportunity, RoomPass, RoomPassResult, RoomWork, ShaftStage,
    StatusBarFrames, StatusBarStock, Surroundings, TimerActivity, TimerCentiseconds, TimerSprite,
    WaitPasses, WorkPass, advance, offer,
};
use scenes::zebes::content::SubtitleChoice;
use sound::{
    CueId, EffectOccasion, EffectOffer, MusicAdmission, MusicChange, MusicPasses, MusicRequest,
};
use types::NamedStart;
use types::options::Language;
use types::save_files::ExploredCells;
use types::supplies::{Reserve, ReserveMode, Supplies};
use types::{Facing, Pair, WholeEnergy};

const NOTHING: [Request; 0] = [];

fn timer_sprites() -> Vec<TimerSprite> {
    Vec::from([TimerSprite(7), TimerSprite(3), TimerSprite(9)])
}

fn ordinary_hud() -> OrdinaryHudInputs {
    OrdinaryHudInputs {
        stock: StatusBarStock(2),
        facing: Facing::Left,
        position: Pair {
            x: Wrapping(128),
            y: Wrapping(180),
        },
        room: RoomName("Invented shaft".to_owned()),
        map: ExploredCells::new(Vec::from_iter(std::iter::repeat_n(3, 256))).unwrap(),
        mini_map_turn: hud::MiniMapTurn::Runs,
        mini_map_power: hud::MiniMapPower::On,
    }
}

fn owners() -> CarriedOwners {
    CarriedOwners {
        health: Health {
            energy: WholeEnergy::new(42).unwrap(),
        },
        supplies: Supplies {
            energy_capacity: WholeEnergy::new(199).unwrap(),
            reserve: Reserve {
                energy: WholeEnergy::new(20).unwrap(),
                capacity: WholeEnergy::new(100).unwrap(),
                mode: ReserveMode::Automatic,
            },
            ammunition: EnumMap::default(),
        },
        ordinary_hud: ordinary_hud(),
        language: Language::Japanese,
    }
}

fn reach_with_hold(time: u32, hold: u8) -> Reach {
    Reach::Reached(ElevatorReach {
        hold,
        countdown: TimerCentiseconds(time),
    })
}

fn reach(time: u32) -> Reach {
    reach_with_hold(time, ElevatorReach::FULL_HOLD)
}

fn entry(light: ScreenLight, hold: u8) -> ElevatorEntry {
    ElevatorEntry {
        reach: ElevatorReach {
            hold,
            countdown: TimerCentiseconds(4_990),
        },
        picture: PreparedPicture {
            timer_sprites: timer_sprites(),
        },
        light,
        published: in_shaft().published,
    }
}

fn result(reach: Reach) -> RoomPassResult {
    RoomPassResult {
        reach,
        picture: PreparedPicture {
            timer_sprites: timer_sprites(),
        },
    }
}

fn begin(reach: Reach) -> BlackoutCut {
    BlackoutCut::Begin(Surroundings {
        owners: owners(),
        result: result(reach),
    })
}

fn in_shaft() -> BlackoutState {
    BlackoutState {
        phase: BlackoutPhase::Shaft,
        light: ScreenLight::Lit(Level::new(5).unwrap()),
        published: BlackoutPicture {
            light: ScreenLight::Lit(Level::new(5).unwrap()),
            timer_sprites: Vec::new(),
        },
        pass: WorkPass::Finished,
        timer: BlackoutTimer {
            time: TimerCentiseconds(5_000),
            activity: TimerActivity::Active,
        },
        shaft: ShaftStage::Rotating,
    }
}

const fn counts() -> Counts {
    Counts {
        finished: FinishedPasses(100),
        status_bar_frames: StatusBarFrames(250),
    }
}

fn whole_pass(state: &mut BlackoutState, counts: &mut Counts, reach: Reach) -> Vec<Request> {
    let mut requests = advance(state, counts, begin(reach));
    requests.extend(advance(state, counts, BlackoutCut::Published));
    requests
}

const fn room_pass(request: &Request) -> Option<&RoomPass> {
    match request {
        Request::RoomPass(pass) => Some(pass),
        Request::StandAndLock
        | Request::DisableShaftInterrupts
        | Request::PrepareSpriteOnly
        | Request::CaptureEscapeSave(_)
        | Request::FinishSaveWrite
        | Request::Music(_)
        | Request::Effect(_)
        | Request::PrepareStationExplosion(_)
        | Request::DispatchExplosion(_) => None,
    }
}

fn only_pass(requests: &[Request]) -> &RoomPass {
    let found = requests.first().and_then(room_pass);
    assert_ne!(found, None, "no room pass: {:?}", requests.first());
    found.expect("no room pass")
}

fn check_hold(state: &mut BlackoutState, counts: &mut Counts) {
    for _ in 0..WaitPasses::WHOLE.get() {
        let requests = whole_pass(state, counts, reach(1));
        let pass = only_pass(&requests);
        assert_eq!(requests.len(), 1);
        assert_eq!(pass.countdown(), CountdownRuns::OnlyShows);
        let bar = pass.work.locked().expect("no locked status bar");
        assert_eq!(bar.ordinary, ordinary_hud());
        assert_eq!(
            pass.sprites,
            vec![PassSprite::Countdown, PassSprite::StandingPicture]
        );
    }
    assert_eq!(state.phase, BlackoutPhase::Fade);
    assert_eq!(state.light, ScreenLight::Lit(Level::new(5).unwrap()));
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));
    assert_eq!(counts.finished, FinishedPasses(162));
    assert_eq!(counts.status_bar_frames, StatusBarFrames(56));
}

#[test]
fn the_scene_runs_from_the_reach_to_the_dispatch() {
    let mut state = in_shaft();
    let mut counts = counts();
    let ordinary = whole_pass(&mut state, &mut counts, Reach::NotReached);
    assert_eq!(ordinary.len(), 1);
    assert_eq!(only_pass(&ordinary).work, RoomWork::Ordinary);
    assert_eq!(only_pass(&ordinary).countdown(), CountdownRuns::Counts);
    let reached = whole_pass(&mut state, &mut counts, reach(4_990));
    assert_eq!(reached.get(1), Some(&Request::StandAndLock));
    assert_eq!(state.phase, BlackoutPhase::Hold(WaitPasses::WHOLE));
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));

    check_hold(&mut state, &mut counts);

    for _ in 0..4 {
        let _ = whole_pass(&mut state, &mut counts, Reach::NotReached);
    }
    assert_eq!(state.light, ScreenLight::Lit(Level::new(1).unwrap()));
    let before_blank = counts.finished;
    check_blank(&mut state, &mut counts, before_blank);
    let route = FlightRoute::ZebesFlight;
    check_shaft_clears(&mut state, &mut counts, route);
    check_dispatch(&mut state, &mut counts, before_blank);
    assert_eq!(state.phase, BlackoutPhase::Dispatched(route));
}

fn check_blank(state: &mut BlackoutState, counts: &mut Counts, before_blank: FinishedPasses) {
    let blank = advance(state, counts, begin(Reach::NotReached));
    assert_ne!(only_pass(&blank).work.locked(), None);
    assert_eq!(state.phase, BlackoutPhase::AwaitBlank);
    assert_eq!(state.light, ScreenLight::BLACK);
    for held in [
        BlackoutCut::Continue,
        BlackoutCut::Published,
        begin(Reach::NotReached),
    ] {
        assert_eq!(advance(state, counts, held), NOTHING);
    }
    assert_eq!(counts.finished, before_blank);
    assert_eq!(
        state.published.light,
        ScreenLight::Lit(Level::new(1).unwrap())
    );
}

fn check_shaft_clears(state: &mut BlackoutState, counts: &mut Counts, route: FlightRoute) {
    assert_eq!(
        advance(state, counts, BlackoutCut::VerticalIntervalEnded),
        vec![
            Request::DisableShaftInterrupts,
            Request::PrepareSpriteOnly,
            Request::CaptureEscapeSave(route),
        ]
    );
    assert_eq!(advance(state, counts, BlackoutCut::Continue), NOTHING);
    assert_eq!(advance(state, counts, begin(Reach::NotReached)), NOTHING);
    assert_eq!(
        advance(state, counts, BlackoutCut::SaveCompleted),
        vec![
            Request::FinishSaveWrite,
            Request::Music(MusicRequest {
                change: MusicChange::Silence,
                delay: MusicPasses::new(8).expect("the usual delay"),
                admission: MusicAdmission::DropAtSeven,
            }),
            Request::Effect(EffectOffer::usual(CueId::SamusSilence)),
            Request::Effect(EffectOffer::usual(CueId::BackgroundSilence)),
            Request::Effect(EffectOffer::new(
                CueId::ContactSilence,
                EffectOccasion::Blackout
            )),
            Request::PrepareStationExplosion(route),
        ]
    );
    assert_eq!(state.timer.activity, TimerActivity::Retired);
    assert_eq!(state.timer.time, TimerCentiseconds(4_990));
    assert_eq!(state.shaft, ShaftStage::Cleared);
    assert_eq!(advance(state, counts, begin(Reach::NotReached)), NOTHING);
}

fn check_dispatch(state: &mut BlackoutState, counts: &mut Counts, before_blank: FinishedPasses) {
    assert_eq!(advance(state, counts, BlackoutCut::Published), NOTHING);
    assert_eq!(counts.finished, before_blank.counted_up());
    assert_eq!(state.published.light, ScreenLight::BLACK);
    assert_eq!(state.published.timer_sprites, timer_sprites());
    assert_eq!(advance(state, counts, BlackoutCut::Published), NOTHING);
    assert_eq!(counts.finished, before_blank.counted_up());

    assert_eq!(
        advance(state, counts, begin(Reach::NotReached)),
        [Request::DispatchExplosion(Box::new(DepartureHandoff {
            finished: before_blank.counted_up(),
            subtitles: SubtitleChoice::WithJapanese,
            destination: NamedStart::LandingSite,
            sprites: timer_sprites(),
        }))],
    );
    assert_eq!(advance(state, counts, begin(Reach::NotReached)), NOTHING);
}

#[test]
fn a_scoped_reach_without_the_full_hold_leaves_the_shaft_running() {
    let mut state = in_shaft();
    let counts = counts();
    let grant = offer(&mut state, counts, owners())
        .grant()
        .expect("a finished shaft pass grants a room pass");
    assert_eq!(grant.pass().work, RoomWork::Ordinary);
    assert_eq!(
        grant.complete(&mut state, result(reach_with_hold(4_990, 3))),
        NOTHING
    );
    assert_eq!(state.phase, BlackoutPhase::Shaft);
    assert_eq!(state.timer.time, TimerCentiseconds(5_000));
    assert!(matches!(
        offer(&mut state, counts, owners()),
        RoomOpportunity::Withheld
    ));
}

#[test]
fn a_refused_admission_names_its_fault_and_returns_the_entry() {
    let lit = ScreenLight::Lit(Level::new(9).unwrap());
    for (light, hold, fault) in [
        (lit, 3, AdmissionFault::Hold),
        (
            ScreenLight::BLACK,
            ElevatorReach::FULL_HOLD,
            AdmissionFault::Light,
        ),
        (ScreenLight::Lit(Level::BLACK), 3, AdmissionFault::Light),
    ] {
        let refused = entry(light, hold).admit().unwrap_err();
        assert_eq!(refused.fault, fault);
        assert_eq!(refused.entry, entry(light, hold));
    }
    let admitted = entry(lit, ElevatorReach::FULL_HOLD).admit().unwrap();
    assert_eq!(admitted.phase, BlackoutPhase::Hold(WaitPasses::WHOLE));
    assert_eq!(
        admitted.pass,
        WorkPass::Prepared(PreparedPicture {
            timer_sprites: timer_sprites(),
        })
    );
}

#[test]
fn a_pass_without_a_countdown_keeps_no_timer_sprites() {
    let shaft = in_shaft();
    let counts = counts();
    let mut state = BlackoutState {
        phase: BlackoutPhase::Hold(WaitPasses::new(7).unwrap()),
        timer: BlackoutTimer {
            time: shaft.timer.time,
            activity: TimerActivity::Retired,
        },
        ..shaft
    };
    let grant = offer(&mut state, counts, owners())
        .grant()
        .expect("a finished wait pass grants a room pass");
    assert_eq!(grant.pass().sprites, vec![PassSprite::StandingPicture]);
    assert_eq!(
        grant.complete(&mut state, result(Reach::NotReached)),
        NOTHING
    );
    assert_eq!(
        state.pass,
        WorkPass::Prepared(PreparedPicture {
            timer_sprites: Vec::new(),
        })
    );
    assert_eq!(
        state.phase,
        BlackoutPhase::Hold(WaitPasses::new(6).unwrap())
    );
}

#[test]
fn a_prepared_wait_pass_survives_a_restore() {
    let shaft = in_shaft();
    let mut counts = counts();
    let mut state = BlackoutState {
        phase: BlackoutPhase::Hold(WaitPasses::new(2).unwrap()),
        ..shaft
    };
    let _ = advance(&mut state, &mut counts, begin(Reach::NotReached));
    let saved = toml::to_string(&state).unwrap();
    let mut restored: BlackoutState = toml::from_str(&saved).unwrap();
    assert_eq!(restored, state);
    let mut restored_counts: Counts = toml::from_str(&toml::to_string(&counts).unwrap()).unwrap();
    let _ = advance(&mut restored, &mut restored_counts, BlackoutCut::Published);
    assert_eq!(restored.published.timer_sprites, timer_sprites());
    assert_eq!(restored_counts.finished, FinishedPasses(101));
}

#[test]
fn out_of_range_values_are_refused() {
    assert_eq!(WaitPasses::new(0), None);
    assert_eq!(WaitPasses::new(61), None);
    assert_ne!(
        toml::from_str::<BlackoutState>("x").err(),
        None,
        "invalid blackout state"
    );
}

#[test]
fn saved_ordinary_hud_names_minimap_turn_and_power() {
    use hud::{MiniMapPower, MiniMapTurn};

    for (mini_map_turn, mini_map_power) in [
        (MiniMapTurn::Held, MiniMapPower::On),
        (MiniMapTurn::Held, MiniMapPower::Off),
        (MiniMapTurn::Runs, MiniMapPower::On),
        (MiniMapTurn::Runs, MiniMapPower::Off),
    ] {
        let inputs = OrdinaryHudInputs {
            mini_map_turn,
            mini_map_power,
            ..ordinary_hud()
        };
        let encoded = toml::to_string(&inputs).unwrap();
        assert_eq!(
            toml::from_str::<OrdinaryHudInputs>(&encoded).unwrap(),
            inputs
        );
        for (field, value) in [
            ("mini_map_turn", format!("{mini_map_turn:?}")),
            ("mini_map_power", format!("{mini_map_power:?}")),
        ] {
            let named = format!("{field} = \"{value}\"");
            assert_ne!(encoded.find(&named), None);
            let former = encoded.replace(&named, &format!("{field} = true"));
            assert_ne!(
                toml::from_str::<OrdinaryHudInputs>(&former).err(),
                None,
                "former HUD fields"
            );
        }
    }
}
