use super::{
    AdvancePress, EncounterReplies, Fault, FightInput, FrameEnd, Script, State, admit, begins,
    content, played,
};
use data::assets::intro::{Colour, DissolveSets, Palette, Scene};
use scenes::intro::state::{
    ClickTurn, FadingColours, FightVisibility, Glows, IntroStage, IntroState, Shows, Signal,
    StageWait,
};
use scenes::intro::{
    FlashbackRequest, IntroEvent, LENT_EQUIPMENT, Language, RETURNED_EQUIPMENT, Rules,
};
use sound::{MusicHeard, MusicReply};

use render::light::{FadeCount, Level, ScreenLight};
use types::program::{Frames, Program, Step};

fn scene() -> Scene {
    let none = || DissolveSets {
        dims: vec![],
        brightens: vec![],
    };
    let wait = Program(vec![
        Step::Show {
            shows: Shows::Nothing,
            hold: Frames::ONE,
        },
        Step::Signal(Signal::Finish),
        Step::End,
    ]);
    Scene {
        page_one: wait.clone(),
        page_two: wait.clone(),
        page_three: wait.clone(),
        page_four: wait.clone(),
        page_five: wait.clone(),
        page_six: wait.clone(),
        eyes_blinking: wait.clone(),
        eyes_staring: wait.clone(),
        baby: wait.clone(),
        delivery: wait.clone(),
        caret_steady: wait.clone(),
        caret_blinking: wait,
        full: Palette([Colour::BLACK; 256]),
        into_fight: none(),
        out_of_fight: none(),
        to_scene: none(),
        to_text: none(),
        text: vec![],
        caret_colours: vec![],
        caret_figure: render::sprite::SpriteFigure::EMPTY,
        caret_home: [8, 24],
    }
}

fn fading() -> State {
    let intro = IntroState {
        stage: IntroStage::FadingOut,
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

const FINISHED: FrameEnd = FrameEnd::Finished {
    pressed: false,
    music: NONE_WAITS,
    fight: FightInput::Integrated,
};

#[test]
fn the_intro_begins_dark_and_lends_the_equipment_on_its_first_frame() {
    let mut state = begins(Language::English).unwrap();
    assert_eq!(state.intro.stage, IntroStage::Begins);
    assert!(begins(Language::Japanese).is_err());
    let content = content(&scene());
    let report = played(&mut state, FINISHED, &content, Rules::REFERENCE)
        .unwrap()
        .unwrap();
    assert_eq!(state.intro.stage, IntroStage::OpeningLoads);
    assert_eq!(state.intro.brightness, ScreenLight::BLACK);
    assert!(
        report
            .events
            .contains(&IntroEvent::EquipmentSet(LENT_EQUIPMENT))
    );
}

#[test]
fn the_fight_start_requires_its_room_to_run() {
    let mut state = fading();
    state.intro.stage = IntroStage::PageOneWaits;
    let waiting = state.clone();
    let content = content(&scene());
    let pressed = FrameEnd::Finished {
        pressed: true,
        music: NONE_WAITS,
        fight: FightInput::Integrated,
    };
    assert_eq!(
        played(&mut state, pressed, &content, Rules::REFERENCE),
        Err(Fault::ZebesFightRoom)
    );
    assert_eq!(state, waiting, "a refused frame changes nothing");
    assert!(
        played(&mut state, FINISHED, &content, Rules::REFERENCE)
            .unwrap()
            .is_some()
    );
}

#[test]
fn room_play_sees_the_start_and_the_last_visible_frame() {
    let mut state = fading();
    state.intro.stage = IntroStage::PageOneWaits;
    let content = content(&scene());
    let script = Script {
        content: &content,
        rules: Rules::REFERENCE,
    };
    script
        .play(&mut state, (AdvancePress::Any, &NONE_WAITS), |room| {
            assert_eq!(room.state().stage, IntroStage::IntoFight);
            assert!(room.requests().eq([FlashbackRequest::StartZebesFight]));
            Ok((EncounterReplies::QUIET, None))
        })
        .unwrap();

    state.intro.stage = IntroStage::OutOfFight;
    state.intro.dissolve = 1;
    let report = script
        .play(&mut state, (AdvancePress::None, &NONE_WAITS), |room| {
            assert_eq!(room.state().dissolve, 0);
            assert_eq!(room.state().fight, FightVisibility::InFront);
            assert!(
                room.requests()
                    .eq([FlashbackRequest::HideFightSamusAndShots])
            );
            Ok((EncounterReplies::QUIET, None))
        })
        .unwrap();
    assert_eq!(state.intro.fight, FightVisibility::Hidden);
    assert!(report.events.contains(&IntroEvent::Flashback(
        FlashbackRequest::HideFightSamusAndShots
    )));
}

#[test]
fn a_japanese_setting_is_not_played() {
    let state = fading();
    assert!(admit(Language::Japanese, state.intro, state.colours).is_err());
}

#[test]
fn a_lagged_frame_changes_nothing() {
    let mut state = fading();
    let content = content(&scene());
    assert_eq!(
        played(&mut state, FrameEnd::Lagged, &content, Rules::REFERENCE),
        Ok(None)
    );
    assert_eq!(state, fading());
}

#[test]
fn the_intro_ends_returning_the_equipment_and_then_hands_on() {
    let mut state = fading();
    let content = content(&scene());
    let report = played(&mut state, FINISHED, &content, Rules::REFERENCE)
        .unwrap()
        .unwrap();
    assert_eq!(state.intro.stage, IntroStage::Done);
    assert!(
        report
            .events
            .contains(&IntroEvent::EquipmentSet(RETURNED_EQUIPMENT))
    );
    let done = state.clone();
    assert_eq!(
        played(&mut state, FINISHED, &content, Rules::REFERENCE),
        Err(Fault::FlightBegins)
    );
    assert_eq!(state, done, "a refused frame changes nothing");
}
