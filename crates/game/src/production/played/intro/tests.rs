use super::{
    AdvancePress, EncounterReplies, Fault, FightInput, Playback, ScriptCut, ScriptTurn, State,
    admit, begins,
};
use crate::ModeState;
use crate::production::{
    Production, ProductionFault, SceneContent, SceneFrame, SceneOutputs, Unsupported,
};
use enum_map::EnumMap;
use render::{Colour, Palette};
use scenes::intro::state::{
    ClickTurn, FadingColours, FightVisibility, Glows, IntroStage, IntroState, Shows, Signal,
    StageWait,
};
use scenes::intro::{DissolveSets, IntroContent};
use scenes::intro::{
    FlashbackRequest, IntroEvent, LENT_EQUIPMENT, Language, RETURNED_EQUIPMENT, Rules,
    ScriptContext, begin_frame,
};
use scenes::menu::FrameEnd;
use sound::{MusicHeard, MusicReply};

use render::light::{FadeCount, Level, ScreenLight};
use types::program::{Frames, Program, Step};

fn scene() -> IntroContent {
    let none = || DissolveSets {
        dims: Vec::new(),
        brightens: Vec::new(),
    };
    let wait = Program(Vec::from([
        Step::Show {
            shows: Shows::Nothing,
            hold: Frames::ONE,
        },
        Step::Signal(Signal::Finish),
        Step::End,
    ]));
    IntroContent {
        pages: EnumMap::from_array(std::array::repeat(wait.clone())),
        eyes: EnumMap::from_array(std::array::repeat(wait.clone())),
        baby: EnumMap::from_array(std::array::repeat(wait.clone())),
        caret: EnumMap::from_array(std::array::repeat(wait)),
        full: Palette([Colour::BLACK; 256]),
        sets: EnumMap::from_array(std::array::repeat(none())),
        text: Vec::new(),
        caret_colours: Vec::new(),
        caret_home: types::Pair {
            x: core::num::Wrapping(8),
            y: core::num::Wrapping(24),
        },
    }
}

fn fading() -> State {
    intro_start(IntroStage::FadingOut)
}

fn intro_start(stage: IntroStage) -> State {
    let intro = IntroState {
        stage,
        wait: StageWait::ZERO,
        colours: FadingColours::still_black(),
        dissolve: 0,
        height: 0,
        pan: scenes::intro::state::Pan::AT_REST,
        fight: FightVisibility::Hidden,
        baby: None,
        page: None,
        eyes: None,
        caret: None,
        glows: Glows::none(),
        click: ClickTurn::Off,
        brightness: ScreenLight::Lit(Level::new(1).unwrap()),
        fade: FadeCount::ZERO,
    };
    admit(Language::English, intro, Palette([Colour::BLACK; 256])).unwrap()
}

const NONE_WAITS: MusicReply = MusicReply {
    waiting: sound::MusicWaiting::Ready,
    set: None,
    track: MusicHeard::Silence,
};

fn player(initial: State) -> Production {
    let playback = Playback::new(initial, flow::modes::OpeningMusicState::POWER_ON);
    Production::admit_scene(
        ModeState::Intro(crate::IntroState::Script(Box::new(playback))),
        SceneContent::Intro(
            Box::new(scene()),
            data::assets::music::bank().unwrap().into(),
        ),
        crate::production::Rules {
            intro: Rules::REFERENCE,
            ..Default::default()
        },
    )
    .unwrap()
}

#[test]
fn a_pending_intro_end_cannot_resume_on_the_first_page() {
    use flow::modes::{Mode, ModeEnd, OpeningMusicCheckpoint, OpeningMusicPass, OpeningMusicState};
    let bank = data::assets::music::bank().unwrap();
    let checkpoint = OpeningMusicCheckpoint {
        pass: OpeningMusicPass::AwaitingFrameEnd,
        pending_end: Some(ModeEnd::IntroFinished),
        dispatched_file: None,
        music: sound::MusicRequestState::POWER_ON.checkpoint(),
    };
    let opening = OpeningMusicState::admit(checkpoint, Mode::Intro, &bank).unwrap();
    let begun = begins(Language::English).unwrap();
    let intro = begun.intro;
    let state = State {
        intro: IntroState {
            stage: IntroStage::PageOneWaits,
            ..intro
        },
        ..begun
    };
    let playback = Playback::new(state, opening);
    let result = Production::admit_scene(
        ModeState::Intro(crate::IntroState::Script(Box::new(playback))),
        SceneContent::Intro(Box::new(scene()), bank.into()),
        crate::production::Rules::default(),
    );
    assert_eq!(
        result.err(),
        Some(crate::production::AdmissionFault::WrongScope)
    );
}

fn held(game: &Production) -> &State {
    let playback = match &game.state().mode {
        Some(ModeState::Intro(crate::IntroState::Script(playback))) => Some(playback),
        _ => None,
    };
    &playback.expect("expected the held Intro Script").scene
}

fn play(
    game: &mut Production,
    frame: FrameEnd,
) -> Result<Option<Box<scenes::intro::IntroReport>>, ProductionFault> {
    let cut = ScriptCut {
        turn: ScriptTurn::Frame(frame, FightInput::Integrated),
        load: flow::modes::MusicLoadTiming::NoReturn,
    };
    let report = match game.advance(SceneFrame::Intro(cut).into())?.scene {
        Some(SceneOutputs::Intro(report)) => Some(report),
        _ => None,
    };
    Ok(report.expect("expected an Intro scene report after advance"))
}

fn finished() -> FrameEnd {
    FrameEnd::OneFinished(types::Set::default())
}

#[test]
fn the_intro_begins_dark_and_lends_the_equipment_on_its_first_frame() {
    let mut game = player(begins(Language::English).unwrap());
    assert_eq!(held(&game).intro.stage, IntroStage::Begins);
    let report = play(&mut game, finished()).unwrap().unwrap();
    assert_eq!(held(&game).intro.stage, IntroStage::OpeningLoads);
    assert_eq!(held(&game).intro.brightness, ScreenLight::BLACK);
    assert_ne!(
        report
            .events
            .iter()
            .position(|event| event == &IntroEvent::EquipmentSet(LENT_EQUIPMENT)),
        None,
        "the first frame must lend the equipment"
    );
}

#[test]
fn the_fight_start_requires_its_room_to_run() {
    let mut game = player(intro_start(IntroStage::PageOneWaits));
    let before = game.clone();
    let pressed = types::set_of([types::ControllerButton::A]);
    assert_eq!(
        play(&mut game, FrameEnd::OneFinished(pressed)),
        Err(ProductionFault::Unsupported(Unsupported::Intro(
            Fault::ZebesFightRoom
        )))
    );
    assert_eq!(game, before, "a refused frame changes nothing");
    assert_ne!(
        play(&mut game, finished()).unwrap(),
        None,
        "play(&mut game, finished()).unwrap() must not be None"
    );
}

#[test]
fn room_play_sees_the_start_and_the_last_visible_frame() {
    let mut state = intro_start(IntroStage::PageOneWaits);
    let content = scene();
    let script = ScriptContext {
        content: &content,
        rules: Rules::REFERENCE,
    };
    let room = begin_frame(&mut state.intro, AdvancePress::Any, &NONE_WAITS, script);
    assert_eq!(room.state().stage, IntroStage::IntoFight);
    assert_eq!(
        Vec::from_iter(room.requests()),
        [FlashbackRequest::StartZebesFight]
    );
    let _ = room.finish(EncounterReplies::QUIET);

    let entered = state.intro;
    let mut out_of_fight = IntroState {
        stage: IntroStage::OutOfFight,
        dissolve: 1,
        ..entered
    };
    let frame_room = begin_frame(&mut out_of_fight, AdvancePress::None, &NONE_WAITS, script);
    assert_eq!(frame_room.state().dissolve, 0);
    assert_eq!(frame_room.state().fight, FightVisibility::InFront);
    assert_eq!(
        Vec::from_iter(frame_room.requests()),
        [FlashbackRequest::HideFightSamusAndShots]
    );
    let report = frame_room.finish(EncounterReplies::QUIET);
    assert_eq!(out_of_fight.fight, FightVisibility::Hidden);
    assert_ne!(
        report.events.iter().position(
            |event| event == &IntroEvent::Flashback(FlashbackRequest::HideFightSamusAndShots)
        ),
        None,
        "the finished room must report hiding the fight"
    );
}

#[test]
fn a_japanese_setting_is_not_played() {
    let state = fading();
    assert_eq!(
        admit(Language::Japanese, state.intro, state.colours).err(),
        Some(scenes::intro::UnsupportedLanguage(Language::Japanese))
    );
}

#[test]
fn a_lagged_frame_preserves_the_scene_until_work_finishes() {
    let mut game = player(fading());
    assert_eq!(play(&mut game, FrameEnd::NoneFinished), Ok(None));
    assert_eq!(held(&game), &fading());
    let saved = game.save().unwrap();
    let mut restored = game.restore_from(&saved).unwrap();
    let report = play(&mut game, finished()).unwrap();
    assert_ne!(report, None, "report must not be None");
    assert_eq!(play(&mut restored, finished()), Ok(report));
    assert_eq!(game, restored);
}

#[test]
fn the_intro_ends_returning_the_equipment_and_then_hands_on() {
    let mut game = player(fading());
    let report = play(&mut game, finished()).unwrap().unwrap();
    assert_eq!(held(&game).intro.stage, IntroStage::Done);
    assert_ne!(
        report
            .events
            .iter()
            .position(|event| event == &IntroEvent::EquipmentSet(RETURNED_EQUIPMENT)),
        None,
        "the last frame must return the equipment"
    );
    let done = game.clone();
    assert_eq!(
        play(&mut game, finished()),
        Err(ProductionFault::Unsupported(Unsupported::Intro(
            Fault::FlightBegins
        )))
    );
    assert_eq!(game, done, "a refused frame changes nothing");
}
