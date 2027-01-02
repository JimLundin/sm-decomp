mod boot_playback;

use super::{
    Answers, Content, Fault, FileStart, FrameInput, Options, Rules, Screen, Screens, Sound, State,
    frame,
};
use ::save_files::{Destination, PlayerProfile, RestartPoint, RunSnapshot};
use flow::modes::OpeningMusicState;
use render::light::{Level, ScreenLight};
use scenes::boot::{BEFORE_LOGO, DriverUpload, FinishedFrames, SETTLING, SOUND_LOADING};
use scenes::intro::IntroContent;
use scenes::title::TitleStage;
use shared_random::{RandomNumber, power_on_sequence};
use types::file_select::Slot;
use types::options::{FileBegins, Settings, SpecialSetting};
use types::{ControllerButton, Set, set_of};

fn begins(file: Option<FileBegins>) -> Answers {
    Answers {
        save: scenes::file_select::SaveMemory::default(),
        pending_buttons: Set::default(),
        file: file.map(|begins| file_start(begins, selected_run(Destination::Intro))),
    }
}

fn selected_run(destination: Destination) -> RunSnapshot {
    use crate::exact::save_files::EncodedRun;
    use ::save_files::Gear;
    use types::supplies::Stock;
    let format = crate::exact::save_files::Format::test_format();
    let run = format.decode(&EncodedRun::zeroed());
    let no_gear = Gear {
        items: Set::default(),
        beams: Set::default(),
        unnamed: ::save_files::UnnamedParts::NONE,
    };
    let RunSnapshot {
        profile, restart, ..
    } = run;
    RunSnapshot {
        profile: PlayerProfile {
            energy: Stock {
                count: 99,
                capacity: 99,
            },
            reserves: Stock::EMPTY,
            owned: no_gear,
            in_use: no_gear,
            controls: types::save_files::default_controls(),
            ammunition: enum_map::EnumMap::default(),
            settings: Settings::default(),
            ..profile
        },
        restart: RestartPoint {
            destination,
            ..restart
        },
        ..run
    }
}

fn file_start(begins: FileBegins, run: RunSnapshot) -> FileStart {
    let boxed = Box::new(run);
    FileStart {
        begins,
        entry: scenes::options::HandOn {
            file: scenes::options::FileStart::Starts(boxed.profile.settings),
            run: boxed,
        },
    }
}

const fn end(work: scenes::menu::FrameEnd) -> FrameInput {
    FrameInput {
        load: flow::modes::MusicLoadTiming::MayReturn,
        work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
        work,
        upload: DriverUpload::Continuing,
    }
}

const fn unfinished() -> FrameInput {
    end(scenes::menu::FrameEnd::NoneFinished)
}

fn finished() -> FrameInput {
    end(scenes::menu::FrameEnd::OneFinished(Set::default()))
}

fn content() -> Content {
    Content {
        music: data::assets::music::bank().unwrap(),
        actors: None,
        intro: IntroContent {
            pages: enum_map::EnumMap::from_fn(empty_script),
            eyes: enum_map::EnumMap::from_fn(empty_script),
            baby: enum_map::EnumMap::from_fn(empty_script),
            caret: enum_map::EnumMap::from_fn(empty_script),
            full: render::Palette::BLACK,
            sets: enum_map::EnumMap::from_fn(no_dissolve),
            text: Vec::new(),
            caret_colours: Vec::new(),
            caret_home: types::Pair {
                x: core::num::Wrapping(0),
                y: core::num::Wrapping(0),
            },
        },
    }
}

fn empty_script<Key>(_: Key) -> scenes::intro::Script {
    types::program::Program(Vec::new())
}

const fn no_dissolve(_: scenes::intro::Dissolve) -> scenes::intro::DissolveSets {
    scenes::intro::DissolveSets {
        dims: Vec::new(),
        brightens: Vec::new(),
    }
}

fn fixture_clock() -> frame::State {
    frame::State::opening(5, power_on_sequence())
}

fn step(
    state: &mut State<OpeningMusicState>,
    clock: &mut Option<frame::State>,
    frame: FrameInput,
) -> Result<Vec<Sound>, Fault> {
    step_with(state, clock, frame, &begins(Some(FileBegins::Intro)))
}

fn power_on(state: &State<OpeningMusicState>) -> scenes::boot::PowerOnState {
    state.boot().expect("the title has begun")
}

const fn driver_ended() -> FrameInput {
    FrameInput {
        load: flow::modes::MusicLoadTiming::MayReturn,
        work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
        work: scenes::menu::FrameEnd::NoneFinished,
        upload: DriverUpload::Ended,
    }
}

#[test]
fn the_boot_runs_from_power_on_until_the_title_begins() {
    let mut clock = None;
    let mut state = State::AT_POWER_ON;
    for _ in 0..17 {
        let _ = step(&mut state, &mut clock, unfinished()).unwrap();
    }
    assert_eq!(power_on(&state).position, BEFORE_LOGO);
    let _ = step(&mut state, &mut clock, finished()).unwrap();
    let lit = power_on(&state);
    assert_eq!(lit.screen, ScreenLight::Lit(Level::new(1).unwrap()));
    assert_eq!(lit.frames, FinishedFrames(1));
    for _ in 0..149 {
        let _ = step(&mut state, &mut clock, finished()).unwrap();
    }
    assert_eq!(power_on(&state).position, SOUND_LOADING);
    let _ = step(&mut state, &mut clock, unfinished()).unwrap();
    let _ = step(&mut state, &mut clock, driver_ended()).unwrap();
    assert_eq!(power_on(&state).position, SETTLING);
    assert_eq!(power_on(&state).frames, FinishedFrames::ZERO);
    let _ = step(&mut state, &mut clock, finished()).unwrap();
    let screens = state.screens().cloned().expect("the title has not begun");
    assert_eq!(
        screens.screen.title().map(|title| title.stage),
        Some(TitleStage::Loading)
    );
    assert_eq!(clock.unwrap().finished_frames, 1);
    assert_eq!(clock.unwrap().random.number, RandomNumber(758));
    let two = step(&mut state, &mut clock, two_finished_idle());
    assert_eq!(
        two,
        Err(Fault::TitleLeft),
        "the opening plays on, a later piece"
    );
    assert_eq!(
        state,
        State::Screens(screens),
        "a refused frame changes nothing"
    );
}

fn shooting_with(run: RunSnapshot, button: ControllerButton) -> RunSnapshot {
    use types::save_files::{Binding, Control};
    let profile = run.profile;
    let controls = profile.controls.map(|control, binding| {
        if control == Control::Shoot {
            Binding::Button(button)
        } else {
            binding
        }
    });
    RunSnapshot {
        profile: PlayerProfile {
            controls,
            ..profile
        },
        ..run
    }
}

fn y_shoot_run() -> RunSnapshot {
    use ::save_files::Gear;
    use types::supplies::{Ammo, Stock};

    let run = shooting_with(selected_run(Destination::Intro), ControllerButton::Y);
    let profile = run.profile;
    let ammunition = enum_map::EnumMap::from_fn(|kind| match kind {
        Ammo::Missiles => Stock {
            count: 3,
            capacity: 5,
        },
        Ammo::SuperMissiles | Ammo::PowerBombs => Stock::EMPTY,
    });
    RunSnapshot {
        profile: PlayerProfile {
            energy: Stock {
                count: 73,
                ..profile.energy
            },
            reserves: Stock {
                count: 24,
                capacity: 100,
            },
            ammunition,
            owned: Gear {
                items: set_of([types::Item::MorphBall, types::Item::Bombs]),
                ..profile.owned
            },
            in_use: Gear {
                items: set_of([types::Item::MorphBall]),
                ..profile.in_use
            },
            ..profile
        },
        ..run
    }
}

fn intro_stage(current: &State<OpeningMusicState>) -> Option<scenes::intro::state::IntroStage> {
    current
        .screens()
        .and_then(|screens| screens.screen.intro())
        .map(|intro| intro.scene.intro.stage)
}

#[test]
fn the_options_hand_on_to_the_intro_which_begins_on_the_next_frame() {
    use scenes::intro::state::IntroStage;
    use scenes::options::{OptionsStage, WayOut};

    let settings = Settings {
        moonwalk: SpecialSetting::On,
        ..Settings::default()
    };
    let menu = scenes::options::OptionsState {
        stage: OptionsStage::HandedOn(WayOut::IntroBegins),
        ..scenes::options::OptionsState::begin(settings)
    };
    let run = y_shoot_run();
    let profile = run.profile.clone();
    let mut clock = Some(fixture_clock());
    let mut state = options_with_selection(menu, file_start(FileBegins::Intro, run));
    assert_eq!(step(&mut state, &mut clock, finished()), Ok(Vec::new()));
    assert_eq!(intro_stage(&state), Some(IntroStage::Begins));
    assert_waiting_intro(&state, settings, &profile);

    let _ = step(&mut state, &mut clock, unfinished()).unwrap();
    assert_eq!(
        intro_stage(&state),
        Some(IntroStage::Begins),
        "a lag frame is the platform's"
    );
    let sounds = step(&mut state, &mut clock, finished()).unwrap();
    assert_eq!(intro_stage(&state), Some(IntroStage::OpeningLoads));
    assert_eq!(sounds, opening_sounds());
    assert_eq!(clock.unwrap().finished_frames, 7);
    first_work_carries(&state, settings, &profile.controls);
}

fn assert_waiting_intro(
    state: &State<OpeningMusicState>,
    settings: Settings,
    profile: &PlayerProfile,
) {
    let admitted = state.screens().expect("the intro has not been admitted");
    let intro = admitted
        .screen
        .intro()
        .expect("intro must own the next work");
    assert_eq!(intro.scene.intro.brightness, ScreenLight::BLACK);
    assert_eq!(intro.scene.colours, render::Palette::BLACK);
    assert_eq!(intro.pending, None);
    assert_eq!(intro.actors.rooms, None);
    assert_eq!(intro.actors.entry.settings, settings);
    assert_eq!(intro.actors.buttons(), &profile.controls);
    assert_eq!(intro.actors.energy(), Some(profile.energy));
    assert_eq!(intro.actors.reserves(), profile.reserves);
    assert_eq!(intro.actors.entry.supplies.ammunition, profile.ammunition);
    assert_eq!(intro.actors.owned, profile.owned);
    assert_eq!(intro.actors.gear, profile.in_use);
}

#[test]
fn an_unsupported_intro_language_preserves_the_options_checkpoint() {
    use scenes::options::{OptionsStage, OptionsState, WayOut};
    use types::options::Language;

    let settings = Settings {
        language: Language::Japanese,
        ..Settings::default()
    };
    let mut state = in_options(OptionsState {
        stage: OptionsStage::HandedOn(WayOut::IntroBegins),
        ..OptionsState::begin(settings)
    });
    let before = state.clone();
    let mut clock = Some(fixture_clock());
    let clock_before = clock;

    assert_eq!(
        step(&mut state, &mut clock, finished()),
        Err(Fault::IntroLanguage)
    );
    assert_eq!(state, before);
    assert_eq!(clock, clock_before);
}

fn opening_sounds() -> [Sound; 2] {
    [
        Sound::Music(sound::MusicRequest::stop()),
        Sound::Music(sound::MusicRequest::usual(sound::MusicChange::Set(
            sound::MusicSet::OPENING_FIRST,
        ))),
    ]
}

fn first_work_carries(
    state: &State<OpeningMusicState>,
    settings: Settings,
    controls: &types::save_files::ControlBindings,
) {
    let scene = state
        .screens()
        .and_then(|screens| screens.screen.intro())
        .expect("the first Intro work left its receiver");
    let actor = &scene
        .actors
        .rooms
        .as_ref()
        .expect("the equipment loan created Samus")
        .actor;
    assert_eq!(
        actor.health.energy.whole.get(),
        73,
        "selected new-file energy at first work"
    );
    assert_eq!(
        scene.actors.entry.settings, settings,
        "selected Options settings at first work"
    );
    assert_eq!(
        scene.actors.players_map(),
        Some(controls),
        "selected file controls after the loan"
    );
}

const fn lent_binding(control: types::save_files::Control) -> types::save_files::Binding {
    use types::save_files::{Binding, Control};
    Binding::Button(match control {
        Control::Shoot => ControllerButton::Y,
        Control::Jump => ControllerButton::B,
        Control::Run => ControllerButton::A,
        Control::ItemCancel => ControllerButton::X,
        Control::ItemSelect => ControllerButton::Select,
        Control::AimDown => ControllerButton::R,
        Control::AimUp => ControllerButton::L,
    })
}

#[test]
fn the_lend_creates_samus_owners_and_the_return_reaches_the_weapons_count() {
    use scenes::intro::{LENT_EQUIPMENT, RETURNED_EQUIPMENT};
    use types::supplies::{Ammo, Stock};
    let base = selected_run(Destination::Intro).profile;
    let controls = enum_map::EnumMap::from_fn(lent_binding);
    let file = PlayerProfile { controls, ..base };
    let handoff = scenes::intro::HandOn {
        settings: Settings::default(),
        profile: Box::new(file.clone()),
    };
    let mut actors = super::PlayingIntro::begin(&handoff).unwrap().actors;
    assert_eq!(actors.energy(), Some(file.energy));
    assert_eq!(actors.rooms, None, "actors.rooms must be None");
    actors.equip(LENT_EQUIPMENT).unwrap();
    let room = actors.rooms.as_ref().unwrap();
    assert_eq!(room.actor.health.energy.whole.get(), file.energy.count);
    assert_eq!(actors.players_map(), Some(&file.controls));
    assert_eq!(
        actors.ammunition(Ammo::Missiles),
        Stock {
            count: 900,
            capacity: 900
        }
    );
    actors.equip(RETURNED_EQUIPMENT).unwrap();
    assert_eq!(actors.buttons(), &file.controls);
    assert_eq!(actors.ammunition(Ammo::Missiles), Stock::EMPTY);
}

fn options_begin() -> State<OpeningMusicState> {
    use scenes::file_select::{FileEdits, MenuItem, MenuPhase, WayOut};
    use scenes::file_select::{FileSelectStage, FileSelectState, MenuState};
    let menu = FileSelectState {
        stage: FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Out(WayOut::OptionsBegin),
            cursor: MenuItem::File(Slot::First),
            file_edits: FileEdits::NotOffered,
            fade_wait: render::light::FadeCount::ZERO,
        }),
        screen: ScreenLight::Blank(Level::new(0).unwrap()),
    };
    on_screen(Screen::FileSelect(super::FileSelect {
        menu,
        frame: scenes::file_select::FrameOfWork::Ends,
    }))
}

fn options_stage(state: &State<OpeningMusicState>) -> Option<scenes::options::OptionsStage> {
    match state {
        State::Screens(Screens {
            screen: Screen::Options(options),
            ..
        }) => Some(options.menu.stage),
        State::PowerOn(_) | State::Screens(_) => None,
    }
}

fn step_with(
    state: &mut State<OpeningMusicState>,
    clock: &mut Option<frame::State>,
    frame: FrameInput,
    save: &Answers,
) -> Result<Vec<Sound>, Fault> {
    let mut step = super::FrameStep {
        clock: clock.as_ref().copied(),
        end: frame,
    };
    let sounds = state.step(
        &mut step,
        &super::Session {
            rules: &super::OpeningRules::REFERENCE,
            content: &content(),
            intro_timing: flow::modes::IntroCutTiming::Ordinary,
        },
        save,
    );
    clock.clone_from(&step.clock);
    sounds
}

#[test]
fn the_options_begin_on_the_frame_end_file_select_hands_on_at() {
    use scenes::options::{LoadStep, OptionsStage};
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = options_begin();
    let _ = step_with(&mut state, &mut clock, finished(), &save).unwrap();
    assert_eq!(
        options_stage(&state),
        Some(OptionsStage::Loading(LoadStep::Second)),
        "the frame end is the menu's first load step"
    );
    assert_eq!(clock.unwrap().finished_frames, 6);
}

#[test]
fn an_unfinished_cut_preserves_the_handoff_to_options() {
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = options_begin();
    let _ = step_with(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::NoneFinished),
        &save,
    )
    .unwrap();
    assert_eq!(
        options_stage(&state),
        Some(scenes::options::OptionsStage::Loading(
            scenes::options::LoadStep::First
        ))
    );
    let _ = step_with(&mut state, &mut clock, finished(), &begins(None)).unwrap();
    assert_eq!(
        options_stage(&state),
        Some(scenes::options::OptionsStage::Loading(
            scenes::options::LoadStep::Second
        ))
    );
    assert_eq!(clock.unwrap().finished_frames, 6);
}

#[test]
fn a_file_save_memory_cannot_start_refuses_the_options_begin() {
    let mut clock = Some(fixture_clock());
    let mut state = options_begin();
    let before = state.clone();
    for frame in [end(scenes::menu::FrameEnd::NoneFinished), finished()] {
        assert_eq!(
            step_with(&mut state, &mut clock, frame, &begins(None)),
            Err(Fault::FileUnstarted)
        );
        assert_eq!(state, before, "a refused frame changes nothing");
        assert_eq!(clock, Some(fixture_clock()));
    }
}

#[test]
fn a_file_saved_at_the_ceres_arrival_hands_on_to_the_arrival() {
    let save = begins(Some(FileBegins::CeresArrival));
    let mut clock = Some(fixture_clock());
    let mut state = saved_arrival_options();
    let a = set_of([ControllerButton::A]);
    let _ = step_with(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::OneFinished(a)),
        &save,
    )
    .unwrap();
    let pending = (0..32)
        .find_map(|_| arrival_after_frame(&mut state, &mut clock, &save))
        .expect("Options did not hand on the saved Arrival");
    assert_eq!(
        pending.start.run.restart.destination,
        ::save_files::Destination::CeresArrival
    );
    assert_eq!(pending.light, ScreenLight::BLACK);
}

fn arrival_after_frame(
    state: &mut State<OpeningMusicState>,
    clock: &mut Option<frame::State>,
    save: &Answers,
) -> Option<scenes::arrival::SavedArrival> {
    let _ = step_with(state, clock, finished(), save).unwrap();
    state
        .screens()
        .and_then(|screens| screens.screen.saved_arrival())
        .cloned()
}

fn two_finished_idle() -> FrameInput {
    end(scenes::menu::FrameEnd::TwoFinished([
        Set::default(),
        Set::default(),
    ]))
}

#[test]
fn two_frames_finished_as_file_select_begins_play_the_loads_first_two_steps() {
    use scenes::file_select::{FileSelectStage, FrameOfWork};
    use types::file_select::LoadStep;
    let title = scenes::title::TitleState {
        stage: TitleStage::FileSelectBegins,
        screen: ScreenLight::Blank(Level::new(7).unwrap()),
    };
    let mut clock = Some(fixture_clock());
    let mut state = on_screen(Screen::Title(title));
    let sounds = step(&mut state, &mut clock, two_finished_idle());
    assert_eq!(
        sounds,
        Ok(vec![Sound::Effect(sound::EffectOffer::usual(
            sound::CueId::ContactSilence
        ))])
    );
    let screens = state.screens().expect("the screens have stopped");
    let file_select = screens
        .screen
        .file_select()
        .expect("file select has not begun");
    assert_eq!(
        file_select.menu.stage,
        FileSelectStage::Loading(LoadStep::Step2)
    );
    assert_eq!(file_select.menu.screen, ScreenLight::Blank(Level::BLACK));
    assert_eq!(file_select.frame, FrameOfWork::Ends);
    assert_eq!(clock.unwrap().finished_frames, 7);
    let mut once = power_on_sequence();
    let _ = shared_random::advance_random(&mut once);
    assert_eq!(
        clock.unwrap().random,
        once,
        "the first frame's work goes on through the second: one frame of work, one draw"
    );
}

fn choosing(cursor: scenes::file_select::MenuItem) -> scenes::file_select::FileSelectStage {
    use scenes::file_select::{FileEdits, FileSelectStage, MenuPhase, MenuState};
    FileSelectStage::Menu(MenuState {
        phase: MenuPhase::Choosing,
        cursor,
        file_edits: FileEdits::Offered,
        fade_wait: render::light::FadeCount::ONE,
    })
}

#[test]
fn two_frames_finished_in_the_open_menu_each_draw_and_ask_for_their_sounds() {
    use scenes::file_select::{FileSelectState, FrameOfWork, MenuItem};
    let mut clock = Some(fixture_clock());
    let mut state = on_screen(Screen::FileSelect(super::FileSelect {
        menu: FileSelectState {
            stage: choosing(MenuItem::File(Slot::First)),
            screen: ScreenLight::Lit(Level::new(15).unwrap()),
        },
        frame: FrameOfWork::Ends,
    }));
    let up = set_of([ControllerButton::Up]);
    let sounds = step(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::TwoFinished([up, up])),
    );
    assert_eq!(
        sounds,
        Ok(vec![
            Sound::Effect(sound::EffectOffer::usual(sound::CueId::MenuCursor)),
            Sound::Effect(sound::EffectOffer::usual(sound::CueId::MenuCursor))
        ]),
        "each finished frame's sound, the first frame's first"
    );
    let screens = state.screens().expect("the screens have stopped");
    let file_select = screens.screen.file_select().expect("file select has left");
    assert_eq!(file_select.menu.stage, choosing(MenuItem::Clear));
    assert_eq!(file_select.frame, FrameOfWork::Ends);
    assert_eq!(clock.unwrap().finished_frames, 7);
    let mut twice = power_on_sequence();
    let _ = shared_random::advance_random(&mut twice);
    let _ = shared_random::advance_random(&mut twice);
    assert_eq!(
        clock.unwrap().random,
        twice,
        "each frame ends its work, so each finished frame begins one and draws"
    );
}

#[test]
fn two_frames_finished_as_the_options_begin_play_the_whole_load() {
    use scenes::options::{OptionsItem, OptionsStage};
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = options_begin();
    let two = step_with(&mut state, &mut clock, two_finished_idle(), &save);
    assert_eq!(two, Ok(Vec::new()));
    assert_eq!(
        options_stage(&state),
        Some(OptionsStage::Brightening(OptionsItem::StartGame)),
        "each finished frame is one load step"
    );
    assert_eq!(clock.unwrap().finished_frames, 7);
}

fn on_screen(screen: Screen) -> State<OpeningMusicState> {
    State::Screens(Screens {
        opening: flow::modes::OpeningMusicState::POWER_ON,
        screen,
        enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
    })
}

fn options_with_selection(
    menu: scenes::options::OptionsState,
    selected: FileStart,
) -> State<OpeningMusicState> {
    on_screen(Screen::Options(Options { menu, selected }))
}

fn in_options(menu: scenes::options::OptionsState) -> State<OpeningMusicState> {
    options_with_selection(
        menu,
        file_start(FileBegins::Intro, selected_run(Destination::Intro)),
    )
}

fn saved_arrival_options() -> State<OpeningMusicState> {
    use scenes::options::{OptionsItem, OptionsStage, OptionsState};

    let menu = OptionsState {
        stage: OptionsStage::Choosing(OptionsItem::StartGame),
        screen: ScreenLight::Lit(Level::new(15).unwrap()),
        settings: Settings::default(),
    };
    let run = selected_run(Destination::CeresArrival);
    options_with_selection(menu, file_start(FileBegins::CeresArrival, run))
}

#[test]
fn two_frames_finished_in_the_options_play_in_turn_each_with_its_presses() {
    use scenes::options::OptionsState;
    use scenes::options::{OptionsItem, OptionsStage};
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = in_options(OptionsState {
        stage: OptionsStage::Choosing(OptionsItem::StartGame),
        screen: ScreenLight::Lit(Level::new(15).unwrap()),
        settings: Settings::default(),
    });
    let down = set_of([ControllerButton::Down]);
    let sounds = step_with(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::TwoFinished([down, Set::default()])),
        &save,
    );
    assert_eq!(
        sounds,
        Ok(vec![Sound::Effect(sound::EffectOffer::usual(
            sound::CueId::MenuCursor
        ))]),
        "the second frame's presses are its own"
    );
    assert_eq!(
        options_stage(&state),
        Some(OptionsStage::Choosing(OptionsItem::EnglishText))
    );
    assert_eq!(clock.unwrap().finished_frames, 7);
}

#[test]
fn the_first_of_two_frames_leaving_for_the_intro_is_refused_as_two() {
    use scenes::options::OptionsState;
    use scenes::options::{OptionsItem, OptionsStage};
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = in_options(OptionsState {
        stage: OptionsStage::Leaving {
            cursor: OptionsItem::StartGame,
            begins: FileBegins::Intro,
        },
        screen: ScreenLight::Lit(Level::new(1).unwrap()),
        settings: Settings::default(),
    });
    let before = state.clone();
    let two = step_with(&mut state, &mut clock, two_finished_idle(), &save);
    assert_eq!(
        two,
        Err(Fault::TwoFinished),
        "the second frame is the first of the piece that follows, which no spec states"
    );
    assert_eq!(state, before, "a refused frame changes nothing");
}

#[test]
fn two_frames_finished_as_the_options_hand_on_are_refused_as_two() {
    use scenes::options::OptionsState;
    use scenes::options::{OptionsStage, WayOut};
    let save = begins(Some(FileBegins::Intro));
    let mut clock = Some(fixture_clock());
    let mut state = in_options(OptionsState {
        stage: OptionsStage::HandedOn(WayOut::IntroBegins),
        ..OptionsState::begin(Settings::default())
    });
    let before = state.clone();
    let two = step_with(&mut state, &mut clock, two_finished_idle(), &save);
    assert_eq!(
        two,
        Err(Fault::TwoFinished),
        "the second frame is the intro's first, which its beginning doesn't play"
    );
    assert_eq!(state, before, "a refused frame changes nothing");
}

fn ceres_arrival_cartridge(format: &crate::exact::save_files::Format) -> super::Cartridge {
    use crate::exact::save_files::{BatteryImage, EncodedRun};

    let mut cartridge = super::Cartridge::power_on(format, &BatteryImage::zeroed());
    let decoded = format.decode(&EncodedRun::zeroed());
    let restart = decoded.restart;
    let run = RunSnapshot {
        restart: RestartPoint {
            destination: Destination::CeresArrival,
            ..restart
        },
        ..decoded
    };
    cartridge.state.hold_run(run);
    cartridge
}

#[test]
fn a_file_saved_at_the_ceres_arrival_begins_there_as_save_memory_reports() {
    let format = crate::exact::save_files::Format::test_format();
    let cartridge = ceres_arrival_cartridge(&format);
    assert_eq!(
        cartridge.file_start().map(|file| file.begins),
        Some(FileBegins::CeresArrival)
    );
    let mut run = OptionsRun {
        format,
        cartridge,
        state: saved_arrival_options(),
        clock: Some(fixture_clock()),
    };
    let a = set_of([ControllerButton::A]);
    let report = std::iter::once(a)
        .chain(std::iter::repeat_n(Set::default(), 32))
        .map(|pressed| run.play(pressed))
        .map(Result::unwrap)
        .find(|report| report.music.active == super::Mode::Arrival)
        .expect("Options did not report the saved Arrival");
    assert_eq!(
        report.cartridge_work,
        Some(super::CartridgeWork {
            frame: ::save_files::FrameOfWork::Options(Settings::default()),
            receipt: ::save_files::SaveWork::SettingsFollowed,
        })
    );
    assert_ne!(
        run.state
            .screens()
            .and_then(|screens| screens.screen.saved_arrival()),
        None
    );
}

struct OptionsRun {
    format: crate::exact::save_files::Format,
    cartridge: super::Cartridge,
    state: State<OpeningMusicState>,
    clock: Option<frame::State>,
}

impl OptionsRun {
    fn new(clock: Option<frame::State>, menu: scenes::options::OptionsState) -> Self {
        use crate::exact::save_files::{BatteryImage, EncodedRun};

        let format = crate::exact::save_files::Format::test_format();
        let mut cartridge = super::Cartridge::power_on(&format, &BatteryImage::zeroed());
        cartridge
            .state
            .hold_run(format.decode(&EncodedRun::zeroed()));
        Self {
            state: in_options(menu),
            cartridge,
            format,
            clock,
        }
    }

    fn play(&mut self, pressed: Set<ControllerButton>) -> Result<super::FrameReport, Fault> {
        let super::ClockedReport { report, clock } = self.state.cartridge_step(
            &mut self.cartridge,
            self.clock,
            &super::CartridgeFrame {
                end: end(scenes::menu::FrameEnd::OneFinished(pressed)),
                in_flight: pressed,
                rules: &super::OpeningRules::REFERENCE,
                content: &content(),
                intro: flow::modes::IntroCutTiming::Ordinary,
                format: &self.format,
            },
        )?;
        self.clock = clock;
        Ok(report)
    }
}

#[test]
fn the_started_run_takes_a_setting_the_options_frame_switched() {
    use scenes::options::OptionsState;
    use scenes::options::{OptionsItem, OptionsStage};
    use types::options::Language;
    let mut run = OptionsRun::new(
        Some(fixture_clock()),
        OptionsState {
            stage: OptionsStage::Choosing(OptionsItem::JapaneseText),
            screen: ScreenLight::Lit(Level::new(15).unwrap()),
            settings: Settings::default(),
        },
    );
    let a = set_of([ControllerButton::A]);
    let _ = run.play(a).unwrap();
    let settings = run.cartridge.started().unwrap().profile.settings;
    assert_eq!(settings.language, Language::Japanese);
}

#[test]
fn the_started_run_takes_the_settings_the_options_hand_on_leaves() {
    use scenes::options::OptionsState;
    use scenes::options::{OptionsStage, WayOut};
    let moonwalk = Settings {
        moonwalk: SpecialSetting::On,
        ..Settings::default()
    };
    let mut run = OptionsRun::new(
        Some(fixture_clock()),
        OptionsState {
            stage: OptionsStage::HandedOn(WayOut::IntroBegins),
            ..OptionsState::begin(moonwalk)
        },
    );
    let _ = run.play(Set::default()).unwrap();
    assert_ne!(
        run.state
            .screens()
            .and_then(|screens| screens.screen.intro()),
        None
    );
    assert_eq!(run.cartridge.started().unwrap().profile.settings, moonwalk);
}

fn rebound_after_refusal(
    format: &crate::exact::save_files::Format,
    hands_on: save_files::FrameOfWork,
) -> super::Cartridge {
    use crate::exact::save_files::Unencodable;
    use crate::exact::save_files::{BatteryImage, EncodedRun};

    let run = format.decode(&EncodedRun::zeroed());
    let mut cartridge = super::Cartridge::power_on(format, &BatteryImage::zeroed());
    cartridge.state.activate(Slot::First);
    cartridge
        .state
        .hold_run(shooting_with(run.clone(), ControllerButton::Start));
    let before = cartridge.clone();
    assert_eq!(
        cartridge.frame_end(format, hands_on, scenes::cut::CutEnd::Finished),
        Err(Fault::Cartridge(
            crate::production::save_files::Fault::Unencodable(Unencodable(ControllerButton::Start))
        ))
    );
    assert_eq!(cartridge, before, "a refused save changes nothing");
    cartridge
        .state
        .hold_run(shooting_with(run, ControllerButton::X));
    cartridge
}

#[test]
fn the_arrival_save_of_a_run_binding_start_is_refused_and_changes_nothing() {
    use save_files::{FlightFrame, FrameOfWork};
    let format = crate::exact::save_files::Format::test_format();
    let hands_on = FrameOfWork::Flight(FlightFrame::HandsOn);
    let mut cartridge = rebound_after_refusal(&format, hands_on);
    let mut continuous = cartridge.clone();
    continuous
        .frame_end(&format, hands_on, scenes::cut::CutEnd::Finished)
        .unwrap();

    let original_slot = cartridge.state.cartridge.slots[Slot::First].clone();
    cartridge
        .frame_end(&format, hands_on, scenes::cut::CutEnd::Unfinished)
        .unwrap();
    let partial = &cartridge.state.cartridge.slots[Slot::First];
    assert_ne!(partial.payload, original_slot.payload);
    assert_eq!(partial.primary, original_slot.primary);
    assert_eq!(partial.mirror, original_slot.mirror);

    let pending = cartridge.clone();
    cartridge
        .frame_end(&format, hands_on, scenes::cut::CutEnd::Unfinished)
        .unwrap();
    assert_eq!(cartridge, pending);
    cartridge
        .frame_end(&format, FrameOfWork::Arrival, scenes::cut::CutEnd::Finished)
        .unwrap();
    assert_eq!(cartridge, continuous);
}

fn pending_arrival(
    destination: ::save_files::Destination,
    light: ScreenLight,
) -> scenes::arrival::SavedArrival {
    let run = selected_run(destination);
    scenes::arrival::SavedArrival {
        start: ::save_files::SavedStart {
            settings: run.profile.settings,
            run: Box::new(run),
        },
        light,
    }
}

fn refused_entries() -> [scenes::arrival::SavedArrival; 4] {
    use ::save_files::Destination::{CeresArrival, Intro};
    [
        pending_arrival(Intro, ScreenLight::BLACK),
        pending_arrival(CeresArrival, ScreenLight::Lit(Level::BLACK)),
        pending_arrival(CeresArrival, ScreenLight::Blank(Level::FULL)),
        pending_arrival(CeresArrival, ScreenLight::FULL),
    ]
}

#[test]
fn options_cannot_release_a_wrong_or_unblanked_arrival() {
    use scenes::arrival::SavedArrival;
    use scenes::options::WayOut;

    for entry in refused_entries() {
        let released =
            SavedArrival::released(WayOut::CeresBegins, entry.start.clone(), entry.light);
        assert_eq!(released, Err(entry.start));
    }
}

fn power_on_production() -> crate::production::Production {
    crate::production::Production::power_on(
        &crate::exact::save_files::BatteryImage::zeroed(),
        super::CheckpointContent {
            format: crate::exact::save_files::Format::test_format(),
            scenes: content(),
        },
        super::OpeningRules::REFERENCE,
    )
    .unwrap()
}

#[test]
fn default_opening_keeps_the_original_checkpoint_rules() {
    use crate::production::{self, Production};
    let opening = power_on_production();
    let original = production::Rules {
        front_end: Some(Rules::REFERENCE),
        ..production::Rules::default()
    };
    let saved = opening.save().unwrap();
    let restored = Production::restore(&saved, opening.checkpoint_content(), original).unwrap();
    assert!(restored.eq(&opening), "default opening checkpoint");
}

#[track_caller]
fn restore_checkpoint(
    opening: &crate::production::Production,
    world: crate::production::front_end_admission::scope::Snapshot<OpeningMusicState>,
    continuation: super::Continuation<OpeningMusicState>,
) -> Result<crate::production::Production, crate::production::AdmissionFault> {
    let continued = crate::production::front_end_admission::scope::Snapshot {
        front: Box::new(continuation),
        ..world
    };
    let opened = opening.save().expect("save the opening checkpoint");
    let saved = crate::production::SavedProduction {
        state: canonical::try_to_bytes(&continued).expect("encode the checkpoint test world"),
        ..opened
    };
    opening.restore_from(&saved)
}

fn restored_boot_position(
    opening: &crate::production::Production,
    position: types::program::Cursor,
) -> Result<Option<types::program::Cursor>, crate::production::AdmissionFault> {
    let state = State::PowerOn(scenes::boot::PowerOnState {
        position,
        ..scenes::boot::PowerOnState::AT_POWER_ON
    });
    restore_checkpoint(
        opening,
        opening.opening().unwrap().snapshot.clone(),
        super::Continuation { state },
    )
    .map(|restored| restored.front_end().and_then(State::boot))
    .map(|boot| boot.map(|power_on| power_on.position))
}

#[test]
fn boot_checkpoints_require_a_reachable_timeline_position() {
    use crate::production::AdmissionFault;
    use scenes::boot::LogoHoldFrames;
    use types::program::{At, Cursor, Frames, StepIndex};
    let opening = power_on_production();
    let restore = |position| restored_boot_position(&opening, position);
    let holding = Rules::REFERENCE
        .power_on
        .logo_hold_at(LogoHoldFrames(119))
        .unwrap();
    assert_eq!(restore(holding), Ok(Some(holding)));
    for position in [
        Cursor {
            at: At::Before(StepIndex(usize::MAX)),
            ..BEFORE_LOGO
        },
        Cursor {
            hold: Frames::of::<2>(),
            ..SOUND_LOADING
        },
        Cursor {
            hold: Frames::of::<122>(),
            ..holding
        },
    ] {
        assert_eq!(
            restore(position),
            Err(AdmissionFault::FrontEnd(Fault::CheckpointContent))
        );
    }
}

#[test]
fn a_pending_checkpoint_requires_the_ceres_route_and_blank_level_zero() {
    use crate::production::AdmissionFault;

    let opening = power_on_production();
    let mut world = opening.opening().unwrap().snapshot.clone();
    let cartridge = world.cartridge.as_mut();
    cartridge.state.activate(Slot::First);
    let valid = pending_arrival(Destination::CeresArrival, ScreenLight::BLACK);
    restore_pending(&opening, &mut world, valid).unwrap();
    for entry in refused_entries() {
        assert_eq!(
            restore_pending(&opening, &mut world, entry),
            Err(AdmissionFault::FrontEnd(Fault::CheckpointContent))
        );
    }
}

fn restore_pending(
    opening: &crate::production::Production,
    world: &mut crate::production::front_end_admission::scope::Snapshot<OpeningMusicState>,
    entry: scenes::arrival::SavedArrival,
) -> Result<(), crate::production::AdmissionFault> {
    let run = entry.start.run.as_ref().clone();
    world.cartridge.as_mut().state.hold_run(run);
    let state = super::Continuation {
        state: on_screen(Screen::SavedArrival(Box::new(entry))),
    };
    let _ = world.clock.insert(fixture_clock());
    restore_checkpoint(opening, world.clone(), state.clone())
        .map(|restored| assert_eq!(restored.front_end(), Some(&state.state)))
}

#[test]
fn first_work_cannot_bypass_route_and_blank_level() {
    let content = crate::production::played::tests::content();
    for entry in refused_entries() {
        let goal = render::Palette::BLACK;
        assert_eq!(entry.clone().begin(&content.start, goal), Err(entry));
    }
}

impl State<OpeningMusicState> {
    const fn screens(&self) -> Option<&Screens<OpeningMusicState>> {
        match self {
            Self::Screens(screens) => Some(screens),
            Self::PowerOn(_) => None,
        }
    }

    const fn boot(&self) -> Option<scenes::boot::PowerOnState> {
        match self {
            &Self::PowerOn(boot) => Some(boot),
            Self::Screens(_) => None,
        }
    }
}

impl Screen {
    fn intro(&self) -> Option<&super::PlayingIntro> {
        match self {
            Self::Intro(intro) => Some(intro.as_ref()),
            Self::Title(_) | Self::FileSelect(_) | Self::Options(_) | Self::SavedArrival(_) => None,
        }
    }

    const fn title(&self) -> Option<&scenes::title::TitleState> {
        match self {
            Self::Title(title) => Some(title),
            Self::FileSelect(_) | Self::Intro(_) | Self::Options(_) | Self::SavedArrival(_) => None,
        }
    }

    fn saved_arrival(&self) -> Option<&scenes::arrival::SavedArrival> {
        match self {
            Self::SavedArrival(pending) => Some(pending.as_ref()),
            Self::Title(_) | Self::FileSelect(_) | Self::Intro(_) | Self::Options(_) => None,
        }
    }

    const fn file_select(&self) -> Option<&super::FileSelect> {
        match self {
            Self::FileSelect(file_select) => Some(file_select),
            Self::Title(_) | Self::Intro(_) | Self::Options(_) | Self::SavedArrival(_) => None,
        }
    }
}

#[test]
fn a_restored_first_write_finishes_even_after_the_binding_becomes_unencodable() {
    use save_files::{FlightFrame, FrameOfWork, SaveWork};
    use scenes::cut::CutEnd::{Finished, Unfinished};

    let format = crate::exact::save_files::Format::test_format();
    let hands_on = FrameOfWork::Flight(FlightFrame::HandsOn);
    let mut cartridge = rebound_after_refusal(&format, hands_on);
    let mut complete = cartridge.clone();
    complete.frame_end(&format, hands_on, Finished).unwrap();
    assert_eq!(
        cartridge.frame_end_report(&format, hands_on, Unfinished),
        Ok(SaveWork::PayloadWritten)
    );
    let bytes = canonical::try_to_bytes(&cartridge).unwrap();
    drop(cartridge);
    let mut resumed: super::Cartridge = canonical::from_bytes(&bytes).unwrap();
    let started = resumed.started().unwrap().clone();
    let invalid = shooting_with(started, ControllerButton::Start);
    resumed.state.hold_run(invalid.clone());
    complete.state.hold_run(invalid);
    let held = resumed.clone();
    assert_eq!(
        resumed.frame_end_report(&format, hands_on, Unfinished),
        Ok(SaveWork::Nothing)
    );
    assert_eq!(resumed, held);
    assert_eq!(
        resumed.frame_end_report(&format, hands_on, Finished),
        Ok(SaveWork::Nothing)
    );
    assert_eq!(resumed, complete);
}

#[test]
fn mixed_opening_commits_progress_only_with_a_complete_cut() {
    use crate::production::{self, Production, ProductionFault, SceneFrame, System, Unsupported};
    let live = power_on_production();
    let snapshot = &live.opening().unwrap().snapshot;
    let state = snapshot.handoff(crate::ModeState::FrontEnd(snapshot.front.clone()));
    let seed = crate::State {
        progress: Some(session::progress::Progress::default()),
        ..state
    };
    let bytes = crate::exact::checkpoint::save_world(&seed).unwrap();
    let mut mixed = Production::admit_world(
        seed,
        set_of([System::Scene, System::Progress]),
        live.checkpoint_content(),
        live.full_context().rules,
    )
    .unwrap();
    assert_eq!(mixed.independent(), None);
    assert_eq!(mixed.save().unwrap().state, bytes);
    let before = mixed.save().unwrap();
    let reports = [session::progress::Report::ZebetiteDestroyed];
    assert_eq!(
        mixed.advance(reports.as_slice().into()),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(mixed.save().unwrap(), before);
    let mut resumed = mixed.restore_from(&before).unwrap();
    let input = production::FrameInput {
        progress: Some(&reports),
        scene: Some(SceneFrame::FrontEnd(boot_cut())),
        ..production::FrameInput::default()
    };
    let turn = mixed.advance(input).unwrap();
    assert_eq!(resumed.advance(input), Ok(turn));
    assert_eq!(resumed.progress().unwrap().zebetites.get(), 1);
    assert_ne!(resumed.front_end(), live.front_end());
    assert_eq!(resumed.save().unwrap(), mixed.save().unwrap());
}

#[test]
fn equal_opening_states_can_have_different_checkpoint_rules() {
    use crate::production::{AdmissionFault, Production};
    use scenes::flashback::{self, ContactRules, HitThreshold};
    let original = power_on_production();
    let opening = original.opening().unwrap();
    let reference = flashback::Rules::REFERENCE;
    let changed = super::OpeningRules {
        screens: opening.rules.screens,
        flashback: flashback::Rules {
            contact: ContactRules {
                hits: HitThreshold::new(1).unwrap(),
                ..reference.contact
            },
            ..reference
        },
    };
    let alternate = Production::start_files(
        (*opening.snapshot.cartridge).clone(),
        (*opening.content).clone(),
        changed,
    )
    .unwrap();
    let saved = alternate.save().unwrap();
    assert_eq!(saved.state, original.save().unwrap().state);
    assert_eq!(
        original.has_same_state(&alternate),
        original.front_end() == alternate.front_end()
    );
    assert_eq!(
        original.restore_from(&saved),
        Err(AdmissionFault::RulesChanged)
    );
}

fn boot_cut() -> super::Cut {
    super::Cut {
        end: finished(),
        in_flight: Set::default(),
        intro: flow::modes::IntroCutTiming::Ordinary,
    }
}

#[test]
fn mixed_opening_refuses_an_unselected_appearance_pack() {
    use crate::production::{self, Production, System};
    let live = power_on_production();
    let snapshot = &live.opening().unwrap().snapshot;
    let state = snapshot.handoff(crate::ModeState::FrontEnd(snapshot.front.clone()));
    let spare = production::played::tests::content().appearance;
    let content = live.checkpoint_content();
    let mut mixed = Production::admit_world(
        crate::State {
            progress: Some(session::progress::Progress::default()),
            ..state
        },
        set_of([System::Scene, System::Progress]),
        production::Content {
            appearance: Some(Box::new(spare)),
            ..content
        },
        live.full_context().rules,
    )
    .unwrap();
    let before = mixed.save().unwrap();
    assert_eq!(
        mixed.switch_look(None),
        Err(data::assets::samus::looks::Fault::NoAppearance)
    );
    assert_eq!(mixed.save().unwrap(), before);
}

fn with_opening_audio(live: &crate::production::Production) -> crate::production::Production {
    use crate::production::{self, Production, System, tests::fixtures};
    let seed = crate::State {
        audio: Some(Box::new(fixtures::transport())),
        ..live.opening().unwrap().checkpoint()
    };
    let bytes = crate::exact::checkpoint::save_world(&seed).unwrap();
    let mixed = Production::admit_world(
        seed,
        set_of([System::Scene, System::Audio]),
        production::Content {
            audio: Some(Box::new(fixtures::audio_content())),
            ..live.checkpoint_content()
        },
        live.full_context().rules,
    )
    .unwrap();
    assert_eq!(mixed.save().unwrap().state, bytes);
    mixed
}

#[test]
fn audio_and_opening_commit_only_after_the_complete_turn() {
    use crate::production::{
        AudioFrame, FrameInput, ProductionFault, SceneFrame, System, Unsupported, tests::fixtures,
    };
    let live = power_on_production();
    let mut mixed = with_opening_audio(&live);
    let saved = mixed.save().unwrap();
    let audio = FrameInput::from(AudioFrame {
        work: &[],
        cadence: fixtures::silent_cadence(),
    });
    assert_eq!(
        mixed.advance(audio),
        Err(ProductionFault::Unsupported(
            Unsupported::MissingSystemInput(System::Scene)
        ))
    );
    assert_eq!(mixed.save().unwrap(), saved);
    let mut resumed = mixed.restore_from(&saved).unwrap();
    let input = FrameInput {
        scene: Some(SceneFrame::FrontEnd(boot_cut())),
        ..audio
    };
    let bus = mixed.advance(input).unwrap();
    assert_ne!(bus.audio, None);
    assert_eq!(resumed.advance(input), Ok(bus));
    assert_ne!(mixed.front_end(), live.front_end());
    assert_eq!(resumed, mixed);
}
