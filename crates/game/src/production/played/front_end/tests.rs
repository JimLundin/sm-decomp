use super::{
    Answers, Content, Fault, FileStart, FrameClock, FrameInput, Options, Rules, Screen, Screens,
    Sound, State,
};
use ::save_files::{Destination, PlayerProfile, RestartPoint, RunSnapshot};
use render::light::{Level, ScreenLight};
use scenes::boot::{BEFORE_LOGO, DriverUpload, FinishedFrames, SETTLING, SOUND_LOADING};
use scenes::intro::IntroContent;
use scenes::title::TitleStage;
use shared_random::{RandomNumber, power_on_random_reset};
use types::file_select::Slot;
use types::options::{FileBegins, Settings, SpecialSetting};
use types::{ControllerButton, Set, set_of};

const NEW_GAME: Begins = Begins(Some(FileBegins::Intro));

struct Begins(Option<FileBegins>);

impl scenes::file_select::SaveMemory for Begins {
    fn files(&self) -> Set<Slot> {
        Set::default()
    }

    fn last_chosen(&self) -> Option<Slot> {
        None
    }
}

impl Answers for Begins {
    fn intro_timing(&self) -> flow::modes::IntroCutTiming<'_> {
        flow::modes::IntroCutTiming::Ordinary
    }
    fn pending_buttons(&self) -> Set<ControllerButton> {
        Set::default()
    }
    fn file(&self) -> Option<FileStart> {
        self.0
            .map(|begins| file_start(begins, selected_run(Destination::Intro)))
    }
}

fn selected_run(destination: Destination) -> RunSnapshot {
    use ::save_files::{EncodedRun, Gear, SaveFormat};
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

fn finished() -> FrameInput {
    end(scenes::menu::FrameEnd::OneFinished(Set::default()))
}

fn content() -> Content {
    Content {
        music: data::assets::music::bank().unwrap().into(),
        actors: None,
        intro: IntroContent {
            pages: enum_map::enum_map! { _ => types::program::Program(Vec::new()) },
            eyes: enum_map::enum_map! { _ => types::program::Program(Vec::new()) },
            baby: enum_map::enum_map! { _ => types::program::Program(Vec::new()) },
            caret: enum_map::enum_map! { _ => types::program::Program(Vec::new()) },
            full: render::Palette::BLACK,
            sets: enum_map::enum_map! {
                _ => scenes::intro::DissolveSets {
                    dims: Vec::new(),
                    brightens: Vec::new(),
                },
            },
            text: Vec::new(),
            caret_colours: Vec::new(),
            caret_home: types::Pair {
                x: core::num::Wrapping(0),
                y: core::num::Wrapping(0),
            },
        },
    }
}

fn fixture_clock() -> FrameClock {
    FrameClock::opening(5, power_on_random_reset())
}

fn step(
    state: &mut State,
    clock: &mut Option<FrameClock>,
    frame: FrameInput,
) -> Result<Vec<Sound>, Fault> {
    step_with(state, clock, frame, &NEW_GAME)
}

fn power_on(state: &State) -> scenes::boot::PowerOnState {
    state.boot().expect("the title has begun")
}

#[test]
fn the_boot_runs_from_power_on_until_the_title_begins() {
    let mut clock = None;
    let mut state = State::AT_POWER_ON;
    for _ in 0..17 {
        let _ = step(
            &mut state,
            &mut clock,
            end(scenes::menu::FrameEnd::NoneFinished),
        )
        .unwrap();
    }
    assert_eq!(power_on(&state).position, BEFORE_LOGO);
    let _ = step(&mut state, &mut clock, finished()).unwrap();
    let lit = power_on(&state);
    assert_eq!(lit.screen, ScreenLight::Lit(Level::new(1).unwrap()));
    assert_eq!(lit.frames, FinishedFrames(1));
    while power_on(&state).position != SOUND_LOADING {
        let _ = step(&mut state, &mut clock, finished()).unwrap();
    }
    let _ = step(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::NoneFinished),
    )
    .unwrap();
    let ended = FrameInput {
        load: flow::modes::MusicLoadTiming::MayReturn,
        work_end: flow::modes::OpeningWorkTiming::AtFrameEnd,
        work: scenes::menu::FrameEnd::NoneFinished,
        upload: DriverUpload::Ended,
    };
    let _ = step(&mut state, &mut clock, ended).unwrap();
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
    let two = step(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::TwoFinished([Set::default(); 2])),
    );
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

#[test]
fn the_options_hand_on_to_the_intro_which_begins_on_the_next_frame() {
    use scenes::intro::state::IntroStage;
    use scenes::options::{OptionsStage, WayOut};
    use types::save_files::{Binding, Control};

    let settings = Settings {
        moonwalk: SpecialSetting::On,
        ..Settings::default()
    };
    let menu = scenes::options::OptionsState {
        stage: OptionsStage::HandedOn(WayOut::IntroBegins),
        ..scenes::options::OptionsState::begin(settings)
    };
    let base = selected_run(Destination::Intro);
    let PlayerProfile {
        energy,
        mut controls,
        ..
    } = base.profile;
    controls[Control::Shoot] = Binding::Button(ControllerButton::Y);
    let profile = base.profile;
    let run = RunSnapshot {
        profile: PlayerProfile {
            energy: types::supplies::Stock {
                count: 73,
                ..energy
            },
            controls,
            ..profile
        },
        ..base
    };
    let mut clock = Some(fixture_clock());
    let mut state = options_with_selection(menu, file_start(FileBegins::Intro, run));
    let intro_stage = |current: &State| match current {
        State::Screens(Screens {
            screen: Screen::Intro(intro),
            ..
        }) => Some(intro.scene.intro.stage),
        State::PowerOn(_) | State::Screens(_) => None,
    };
    assert_eq!(step(&mut state, &mut clock, finished()), Ok(Vec::new()));
    assert_eq!(intro_stage(&state), Some(IntroStage::Begins));
    let admitted = state.screens().expect("the intro has not been admitted");
    let intro = admitted
        .screen
        .intro()
        .expect("intro must own the next work");
    assert_eq!(intro.actors.entry.settings, settings);
    assert_eq!(intro.actors.buttons(), &controls);

    let _ = step(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::NoneFinished),
    )
    .unwrap();
    assert_eq!(
        intro_stage(&state),
        Some(IntroStage::Begins),
        "a lag frame is the platform's"
    );
    let sounds = step(&mut state, &mut clock, finished()).unwrap();
    assert_eq!(intro_stage(&state), Some(IntroStage::OpeningLoads));
    assert_eq!(
        sounds,
        [
            Sound::Music(sound::MusicRequest::stop()),
            Sound::Music(sound::MusicRequest::usual(sound::MusicChange::Set(
                sound::MusicSet::OPENING_FIRST
            )))
        ]
    );
    assert_eq!(clock.unwrap().finished_frames, 7);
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
        Some(&controls),
        "selected file controls after the loan"
    );
}

#[test]
fn the_lend_creates_her_owners_and_the_return_reaches_the_weapons_count() {
    use scenes::intro::{LENT_EQUIPMENT, RETURNED_EQUIPMENT};
    use types::ControllerButton;
    use types::save_files::{Binding, Control};
    use types::supplies::{Ammo, Stock};
    let base = selected_run(Destination::Intro).profile;
    let controls = enum_map::enum_map! {
        Control::Shoot => Binding::Button(ControllerButton::Y),
        Control::Jump => Binding::Button(ControllerButton::B),
        Control::Run => Binding::Button(ControllerButton::A),
        Control::ItemCancel => Binding::Button(ControllerButton::X),
        Control::ItemSelect => Binding::Button(ControllerButton::Select),
        Control::AimDown => Binding::Button(ControllerButton::R),
        Control::AimUp => Binding::Button(ControllerButton::L),
    };
    let file = PlayerProfile { controls, ..base };
    let mut actors = super::Actors::waiting(&file, Settings::default());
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

fn options_begin() -> State {
    use scenes::file_select::{CopyAndClear, MenuItem, MenuPhase, WayOut};
    use scenes::file_select::{FileSelectStage, FileSelectState, MenuState};
    let menu = FileSelectState {
        stage: FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Out(WayOut::OptionsBegin),
            cursor: MenuItem::File(Slot::First),
            copy_and_clear: CopyAndClear::NotOffered,
            fade_wait: render::light::FadeCount::ZERO,
        }),
        screen: ScreenLight::Blank(Level::new(0).unwrap()),
    };
    State::Screens(Screens {
        opening: flow::modes::OpeningMusicState::POWER_ON,
        screen: Screen::FileSelect(super::FileSelect {
            menu,
            frame: scenes::file_select::FrameOfWork::Ends,
        }),
        enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
    })
}

fn options_stage(state: &State) -> Option<scenes::options::OptionsStage> {
    match state {
        State::Screens(Screens {
            screen: Screen::Options(options),
            ..
        }) => Some(options.menu.stage),
        State::PowerOn(_) | State::Screens(_) => None,
    }
}

fn step_with(
    state: &mut State,
    clock: &mut Option<FrameClock>,
    frame: FrameInput,
    save: &Begins,
) -> Result<Vec<Sound>, Fault> {
    state.step(
        (clock, frame),
        &super::Session {
            rules: &Rules::REFERENCE,
            content: &content(),
        },
        save,
    )
}

#[test]
fn the_options_begin_on_the_frame_end_file_select_hands_on_at() {
    use scenes::options::{LoadStep, OptionsStage};
    let save = Begins(Some(FileBegins::Intro));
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
    let save = Begins(Some(FileBegins::Intro));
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
    let _ = step_with(&mut state, &mut clock, finished(), &Begins(None)).unwrap();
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
            step_with(&mut state, &mut clock, frame, &Begins(None)),
            Err(Fault::FileUnstarted)
        );
        assert_eq!(state, before, "a refused frame changes nothing");
        assert_eq!(clock, Some(fixture_clock()));
    }
}

#[test]
fn a_file_saved_at_the_ceres_arrival_hands_on_to_the_arrival() {
    let save = Begins(Some(FileBegins::CeresArrival));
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
    state: &mut State,
    clock: &mut Option<FrameClock>,
    save: &Begins,
) -> Option<scenes::arrival::SavedArrival> {
    let _ = step_with(state, clock, finished(), save).unwrap();
    state
        .screens()
        .and_then(|screens| screens.screen.saved_arrival())
        .cloned()
}

fn two_finished_idle() -> FrameInput {
    end(scenes::menu::FrameEnd::TwoFinished([Set::default(); 2]))
}

#[test]
fn two_frames_finished_as_file_select_begins_play_the_loads_first_two_steps() {
    use scenes::file_select::FileSelectStage;
    use scenes::file_select::FrameOfWork;
    use types::file_select::LoadStep;
    let title = scenes::title::TitleState {
        stage: TitleStage::FileSelectBegins,
        screen: ScreenLight::Blank(Level::new(7).unwrap()),
    };
    let mut clock = Some(fixture_clock());
    let mut state = State::Screens(Screens {
        opening: flow::modes::OpeningMusicState::POWER_ON,
        screen: Screen::Title(title),
        enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
    });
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
    let mut once = power_on_random_reset();
    let _ = shared_random::advance_random(&mut once);
    assert_eq!(
        clock.unwrap().random,
        once,
        "the first frame's work goes on through the second: one frame of work, one draw"
    );
}

#[test]
fn two_frames_finished_in_the_open_menu_each_draw_and_ask_for_their_sounds() {
    use scenes::file_select::FrameOfWork;
    use scenes::file_select::{CopyAndClear, MenuItem, MenuPhase};
    use scenes::file_select::{FileSelectStage, FileSelectState, MenuState};
    let choosing = |cursor| {
        FileSelectStage::Menu(MenuState {
            phase: MenuPhase::Choosing,
            cursor,
            copy_and_clear: CopyAndClear::Offered,
            fade_wait: render::light::FadeCount::ONE,
        })
    };
    let mut clock = Some(fixture_clock());
    let mut state = State::Screens(Screens {
        opening: flow::modes::OpeningMusicState::POWER_ON,
        screen: Screen::FileSelect(super::FileSelect {
            menu: FileSelectState {
                stage: choosing(MenuItem::File(Slot::First)),
                screen: ScreenLight::Lit(Level::new(15).unwrap()),
            },
            frame: FrameOfWork::Ends,
        }),
        enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
    });
    let up = set_of([ControllerButton::Up]);
    let sounds = step(
        &mut state,
        &mut clock,
        end(scenes::menu::FrameEnd::TwoFinished([up; 2])),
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
    let mut twice = power_on_random_reset();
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
    let save = Begins(Some(FileBegins::Intro));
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

fn options_with_selection(menu: scenes::options::OptionsState, selected: FileStart) -> State {
    State::Screens(Screens {
        opening: flow::modes::OpeningMusicState::POWER_ON,
        screen: Screen::Options(Options { menu, selected }),
        enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
    })
}

fn in_options(menu: scenes::options::OptionsState) -> State {
    options_with_selection(
        menu,
        file_start(FileBegins::Intro, selected_run(Destination::Intro)),
    )
}

fn saved_arrival_options() -> State {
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
    let save = Begins(Some(FileBegins::Intro));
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
    let save = Begins(Some(FileBegins::Intro));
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
    let save = Begins(Some(FileBegins::Intro));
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

#[test]
fn a_file_saved_at_the_ceres_arrival_begins_there_as_save_memory_reports() {
    use crate::exact::save_files::Format;
    use ::save_files::{BatteryImage, EncodedRun};
    use save_files::SaveFormat;
    let format = Format::test_format();
    let seed = crate::production::save_files::power_on(&format, &BatteryImage::zeroed());
    let decoded = format.decode(&EncodedRun::zeroed());
    let restart = decoded.restart;
    let run = RunSnapshot {
        restart: RestartPoint {
            destination: Destination::CeresArrival,
            ..restart
        },
        ..decoded
    };
    let mut cartridge = super::Cartridge::from_saved_state(::save_files::SaveFilesState {
        run: Some(run),
        ..seed
    });
    assert_eq!(
        cartridge.file_start().map(|file| file.begins),
        Some(FileBegins::CeresArrival)
    );
    let mut clock = Some(fixture_clock());
    let mut state = saved_arrival_options();
    let content = content();
    let a = set_of([ControllerButton::A]);
    for pressed in std::iter::once(a).chain(std::iter::repeat_n(Set::default(), 32)) {
        let report = state
            .step_with_cartridge_report(
                (&mut cartridge, &mut clock),
                &format,
                &super::CartridgeFrame {
                    end: end(scenes::menu::FrameEnd::OneFinished(pressed)),
                    in_flight: pressed,
                    rules: &Rules::REFERENCE,
                    content: &content,
                    intro: flow::modes::IntroCutTiming::Ordinary,
                },
            )
            .unwrap();
        if report.music.active == super::Mode::Arrival {
            assert_eq!(
                report.cartridge_work,
                Some((
                    ::save_files::FrameOfWork::Options(Settings::default()),
                    ::save_files::SaveWork::SettingsFollowed
                ))
            );
            assert_ne!(
                state
                    .screens()
                    .and_then(|screens| screens.screen.saved_arrival()),
                None
            );
            return;
        }
    }
    panic!("Options did not report the saved Arrival");
}

struct OptionsRun {
    format: crate::exact::save_files::Format,
    cartridge: super::Cartridge,
    state: State,
    clock: Option<FrameClock>,
}

impl OptionsRun {
    fn new(clock: Option<FrameClock>, menu: scenes::options::OptionsState) -> Self {
        use ::save_files::{BatteryImage, EncodedRun};
        use save_files::SaveFormat;
        let format = crate::exact::save_files::Format::test_format();
        let seed = crate::production::save_files::power_on(&format, &BatteryImage::zeroed());
        let cartridge = super::Cartridge::from_saved_state(::save_files::SaveFilesState {
            run: Some(format.decode(&EncodedRun::zeroed())),
            ..seed
        });
        Self {
            state: in_options(menu),
            cartridge,
            format,
            clock,
        }
    }

    fn play(&mut self, pressed: Set<ControllerButton>) -> Result<Vec<Sound>, Fault> {
        self.state.step_with_cartridge(
            (&mut self.cartridge, &mut self.clock),
            &self.format,
            &super::CartridgeFrame {
                end: end(scenes::menu::FrameEnd::OneFinished(pressed)),
                in_flight: pressed,
                rules: &Rules::REFERENCE,
                content: &content(),
                intro: flow::modes::IntroCutTiming::Ordinary,
            },
        )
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

#[test]
fn the_arrival_save_of_a_run_binding_start_is_refused_and_changes_nothing() {
    use crate::exact::save_files::{Format, Unencodable};
    use crate::production::save_files::Fault as SaveFault;
    use ::save_files::{BatteryImage, EncodedRun};
    use save_files::{FlightFrame, FrameOfWork, SaveFormat};
    use types::save_files::{Binding, Control};
    let format = Format::test_format();
    let mut cartridge = super::Cartridge::power_on(&format, &BatteryImage::zeroed());
    cartridge.state.active = Some(Slot::First);
    let mut run = format.decode(&EncodedRun::zeroed());
    run.profile.controls[Control::Shoot] = Binding::Button(ControllerButton::Start);
    cartridge.state.run = Some(run.clone());
    let before = cartridge.clone();
    let hands_on = FrameOfWork::Flight(FlightFrame::HandsOn);
    assert_eq!(
        cartridge.frame_end(&format, hands_on, scenes::cut::CutEnd::Finished),
        Err(Fault::Cartridge(SaveFault::Unencodable(Unencodable(
            ControllerButton::Start
        ))))
    );
    assert_eq!(cartridge, before, "a refused save changes nothing");
    run.profile.controls[Control::Shoot] = Binding::Button(ControllerButton::X);
    cartridge.state.run = Some(run);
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
        &::save_files::BatteryImage::zeroed(),
        std::sync::Arc::new(super::CheckpointContent {
            format: crate::exact::save_files::Format::test_format(),
            scenes: content(),
        }),
        Rules::REFERENCE,
    )
    .unwrap()
}

#[track_caller]
fn restore_checkpoint(
    opening: &crate::production::Production,
    world: &mut crate::State,
    continuation: super::Continuation,
) -> Result<crate::production::Production, crate::production::AdmissionFault> {
    world.mode = Some(crate::ModeState::FrontEnd(Box::new(continuation)));
    let opened = opening.save().expect("save the opening checkpoint");
    let saved = crate::production::SavedProduction {
        state: crate::exact::checkpoint::save_world(world)
            .expect("encode the checkpoint test world"),
        ..opened
    };
    opening.restore_from(&saved)
}

#[test]
fn boot_checkpoints_require_a_reachable_timeline_position() {
    use crate::production::AdmissionFault;
    use scenes::boot::{LogoHoldFrames, PowerOnState};
    use types::program::{At, Cursor, Frames, StepIndex};

    let opening = power_on_production();
    let restore = |position| {
        let state = State::PowerOn(PowerOnState {
            position,
            ..PowerOnState::AT_POWER_ON
        });
        let mut world = opening.world().clone();
        restore_checkpoint(&opening, &mut world, super::Continuation { state })
            .map(|restored| restored.front_end().cloned())
    };
    let holding = Rules::REFERENCE
        .power_on
        .logo_hold_at(LogoHoldFrames(119))
        .unwrap();
    assert!(
        matches!(restore(holding), Ok(Some(State::PowerOn(state))) if state.position == holding)
    );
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
    use super::Continuation;
    use crate::production::AdmissionFault;

    let opening = power_on_production();
    let mut world = opening.world().clone();
    let cartridge = world.cartridge.as_mut().unwrap();
    cartridge.state.active = Some(Slot::First);
    let mut restore = |entry: scenes::arrival::SavedArrival| {
        let run = entry.start.run.as_ref().clone();
        world.cartridge.as_mut().unwrap().state.run = Some(run);
        let state = Continuation {
            state: State::Screens(Screens {
                screen: Screen::SavedArrival(Box::new(entry)),
                opening: flow::modes::OpeningMusicState::POWER_ON,
                enemy_staging: crate::production::played::room_video::EnemyStaging::Cleared,
            }),
        };
        world.frame_clock = Some(fixture_clock());
        restore_checkpoint(&opening, &mut world, state.clone())
            .map(|restored| assert_eq!(restored.front_end(), Some(&state.state)))
    };
    let valid = pending_arrival(Destination::CeresArrival, ScreenLight::BLACK);
    restore(valid).unwrap();
    for entry in refused_entries() {
        assert_eq!(
            restore(entry),
            Err(AdmissionFault::FrontEnd(Fault::CheckpointContent))
        );
    }
}

#[test]
fn first_work_cannot_bypass_route_and_blank_level() {
    let content = crate::production::played::tests::content();
    for entry in refused_entries() {
        let goal = render::Palette::BLACK;
        assert_eq!(entry.clone().begin(&content.start, goal), Err(entry));
    }
}

impl State {
    const fn screens(&self) -> Option<&Screens> {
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
