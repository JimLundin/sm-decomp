#![cfg(test)]

use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{
    Beginning, FileSelectReport, FrameOfWork, MenuSound, Rules, SaveMemory, UnsupportedWayOut,
    begin_after_title, frame_end,
};
use scenes::file_select::{CopyAndClear, HelmetTurn, MenuItem, MenuPhase, TurnLeft, WayOut};
use scenes::file_select::{FileSelectStage, FileSelectState, MenuPace, MenuState};
use scenes::menu::FrameEnd;
use scenes::title::{DemoCountdown, TitleStage, TitleState};
use serde::{Deserialize, Deserializer, Serialize};
use types::file_select::{LoadStep, Slot};
use types::{ControllerButton, Set};

const LOAD_ENDING_STEP: u8 = 4;
const UNSTATED_OFFER: CopyAndClear = CopyAndClear::NotOffered;
const UNSTATED_WAIT: FadeCount = FadeCount::ZERO;
const UNSTATED_COUNTDOWN: DemoCountdown = DemoCountdown::RAN_OUT;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesOverride>,
    before: Option<Before>,
    title: Option<String>,
    title_screen: Option<(String, u8)>,
    finished: u8,
    pressed: Option<Vec<Vec<String>>>,
    input: Option<SaveAnswer>,
    after: After,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesOverride {
    menu_pace: Option<u16>,
    helmet_turn: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    stage: String,
    load_step: Option<u8>,
    screen: (String, u8),
    cursor: Option<String>,
    #[serde(default, rename = "offered", deserialize_with = "copy_and_clear")]
    copy_and_clear: Option<CopyAndClear>,
    fade_wait: Option<u16>,
    chosen: Option<String>,
    turn_left: Option<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    stage: Option<String>,
    load_step: Option<u8>,
    screen: Option<(String, u8)>,
    cursor: Option<String>,
    #[serde(default, rename = "offered", deserialize_with = "copy_and_clear")]
    copy_and_clear: Option<CopyAndClear>,
    fade_wait: Option<u16>,
    chosen: Option<String>,
    turn_left: Option<u8>,
    requests: Option<Vec<String>>,
    frame_goes_on: Option<bool>,
    first_goes_on: Option<bool>,
    unsupported: Option<bool>,
    begun: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SaveAnswer {
    last_slot: Option<String>,
    files: Vec<String>,
}

impl SaveMemory for SaveAnswer {
    fn files(&self) -> Set<Slot> {
        self.files.iter().map(|name| (slot(name), true)).collect()
    }

    fn last_chosen(&self) -> Option<Slot> {
        self.last_slot.as_deref().map(slot)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Flat {
    stage: String,
    load_step: Option<u8>,
    screen: (String, u8),
    cursor: Option<String>,
    copy_and_clear: Option<CopyAndClear>,
    fade_wait: Option<u16>,
    chosen: Option<String>,
    turn_left: Option<u8>,
}

fn slot(name: &str) -> Slot {
    match name {
        "slot-a" => Slot::First,
        "slot-b" => Slot::Second,
        "slot-c" => Slot::Third,
        other => panic!("unknown slot {other}"),
    }
}

const fn slot_name(slot: Slot) -> &'static str {
    match slot {
        Slot::First => "slot-a",
        Slot::Second => "slot-b",
        Slot::Third => "slot-c",
    }
}

fn item(name: &str) -> MenuItem {
    match name {
        "copy" => MenuItem::Copy,
        "clear" => MenuItem::Clear,
        "exit" => MenuItem::Exit,
        other => MenuItem::File(slot(other)),
    }
}

const fn item_name(item: MenuItem) -> &'static str {
    match item {
        MenuItem::File(slot) => slot_name(slot),
        MenuItem::Copy => "copy",
        MenuItem::Clear => "clear",
        MenuItem::Exit => "exit",
    }
}

fn screen((kind, level): &(String, u8)) -> ScreenLight {
    let level = Level::new(*level).expect("a level 0 to 15");
    match kind.as_str() {
        "blank" => ScreenLight::Blank(level),
        "lit" => ScreenLight::Lit(level),
        other => panic!("unknown screen {other}"),
    }
}

fn screen_flat(screen: ScreenLight) -> (String, u8) {
    match screen {
        ScreenLight::Blank(level) => ("blank".to_owned(), level.get()),
        ScreenLight::Lit(level) => ("lit".to_owned(), level.get()),
    }
}

fn load_step(step: u8) -> LoadStep {
    match step {
        0 => LoadStep::Step0,
        1 => LoadStep::Step1,
        2 => LoadStep::Step2,
        3 => LoadStep::Step3,
        other => panic!("no load step {other} before the menu"),
    }
}

const fn load_step_number(step: LoadStep) -> u8 {
    match step {
        LoadStep::Step0 => 0,
        LoadStep::Step1 => 1,
        LoadStep::Step2 => 2,
        LoadStep::Step3 => 3,
    }
}

fn copy_and_clear<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<CopyAndClear>, D::Error> {
    Ok(Some(if bool::deserialize(deserializer)? {
        CopyAndClear::Offered
    } else {
        CopyAndClear::NotOffered
    }))
}

fn way_out(name: &str) -> Option<WayOut> {
    match name {
        "options-begin" => Some(WayOut::OptionsBegin),
        "title-returns" => Some(WayOut::TitleReturns),
        "copy-begins" => Some(WayOut::CopyBegins),
        "clear-begins" => Some(WayOut::ClearBegins),
        _ => None,
    }
}

const fn way_out_name(way: WayOut) -> &'static str {
    match way {
        WayOut::OptionsBegin => "options-begin",
        WayOut::TitleReturns => "title-returns",
        WayOut::CopyBegins => "copy-begins",
        WayOut::ClearBegins => "clear-begins",
    }
}

fn phase(before: &Before) -> MenuPhase {
    match before.stage.as_str() {
        "loading" => MenuPhase::LoadEnding,
        "brightening" => MenuPhase::Brightening,
        "choosing" => MenuPhase::Choosing,
        "confirming" => MenuPhase::Confirming {
            chosen: slot(before.chosen.as_deref().expect("a chosen slot")),
            turn_left: TurnLeft::new(before.turn_left.expect("a turn left")).expect("1 to 255"),
        },
        "leaving" => MenuPhase::Leaving,
        other => {
            let Some(way) = way_out(other) else {
                panic!("unknown stage {other}");
            };
            MenuPhase::Out(way)
        }
    }
}

fn fade_wait(before: &Before) -> FadeCount {
    let Some(wait) = before.fade_wait else {
        return UNSTATED_WAIT;
    };
    FadeCount::new(wait).expect("a fade wait within 32,768")
}

fn state(before: &Before) -> FileSelectState {
    let stage = match (before.stage.as_str(), before.load_step) {
        ("loading", Some(step)) if step < LOAD_ENDING_STEP => {
            FileSelectStage::Loading(load_step(step))
        }
        _ => FileSelectStage::Menu(MenuState {
            phase: phase(before),
            cursor: item(
                before
                    .cursor
                    .as_deref()
                    .expect("a cursor once the menu is ready"),
            ),
            copy_and_clear: before.copy_and_clear.unwrap_or(UNSTATED_OFFER),
            fade_wait: fade_wait(before),
        }),
    };
    FileSelectState {
        stage,
        screen: screen(&before.screen),
    }
}

fn title_stage(name: &str) -> TitleStage {
    match name {
        "begun" => TitleStage::Begun,
        "loading" => TitleStage::Loading,
        "skip-dimming" => TitleStage::SkipDimming,
        "preparing" => TitleStage::Preparing,
        "brightening" => TitleStage::Brightening,
        "title-screen" => TitleStage::TitleScreen {
            countdown: UNSTATED_COUNTDOWN,
        },
        "leaving" => TitleStage::Leaving {
            countdown: UNSTATED_COUNTDOWN,
            next_dim: FadeCount::ONE,
        },
        "opening-plays" => TitleStage::OpeningPlays,
        "demo-begins" => TitleStage::DemoBegins,
        "file-select-begins" => TitleStage::FileSelectBegins,
        other => panic!("unknown title stage {other}"),
    }
}

fn flat(model: FileSelectState) -> Flat {
    let screen = screen_flat(model.screen);
    let menu = match model.stage {
        FileSelectStage::Loading(step) => {
            return Flat {
                stage: "loading".to_owned(),
                load_step: Some(load_step_number(step)),
                screen,
                cursor: None,
                copy_and_clear: None,
                fade_wait: None,
                chosen: None,
                turn_left: None,
            };
        }
        FileSelectStage::Menu(menu) => menu,
    };
    let (stage, load_step, chosen, turn_left) = match menu.phase {
        MenuPhase::LoadEnding => ("loading", Some(LOAD_ENDING_STEP), None, None),
        MenuPhase::Brightening => ("brightening", None, None, None),
        MenuPhase::Choosing => ("choosing", None, None, None),
        MenuPhase::Confirming { chosen, turn_left } => (
            "confirming",
            None,
            Some(slot_name(chosen).to_owned()),
            Some(turn_left.get()),
        ),
        MenuPhase::Leaving => ("leaving", None, None, None),
        MenuPhase::Out(way) => (way_out_name(way), None, None, None),
    };
    Flat {
        stage: stage.to_owned(),
        load_step,
        screen,
        cursor: Some(item_name(menu.cursor).to_owned()),
        copy_and_clear: Some(menu.copy_and_clear),
        fade_wait: Some(menu.fade_wait.get()),
        chosen,
        turn_left,
    }
}

fn buttons(vector: &Vector, names: &[String]) -> Set<ControllerButton> {
    names
        .iter()
        .map(|name| {
            let Some(button) = ControllerButton::from_name(name) else {
                panic!("{}: unknown button {name}", vector.id);
            };
            (button, true)
        })
        .collect()
}

fn frame_end_of(vector: &Vector) -> FrameEnd {
    let pressed = vector.pressed.as_deref().unwrap_or_default();
    assert!(
        pressed.len() <= usize::from(vector.finished),
        "{}: one list per finished frame",
        vector.id
    );
    let frame = |index: usize| {
        let Some(names) = pressed.get(index) else {
            return Set::default();
        };
        buttons(vector, names)
    };
    match vector.finished {
        0 => FrameEnd::NoneFinished,
        1 => FrameEnd::OneFinished(frame(0)),
        2 => FrameEnd::TwoFinished([frame(0), frame(1)]),
        other => panic!("{}: finished must be 0, 1 or 2, not {other}", vector.id),
    }
}

fn rules(vector: &Vector) -> Rules {
    let mut rules = Rules::REFERENCE;
    if let Some(adjusted) = &vector.rules {
        if let Some(pace) = adjusted.menu_pace {
            rules.menu_pace = MenuPace::new(pace).expect("a pace 1 to 256");
        }
        if let Some(turn) = adjusted.helmet_turn {
            rules.helmet_turn = HelmetTurn::new(turn).expect("a turn 1 to 255");
        }
    }
    rules
}

const fn sound_name(sound: MenuSound) -> &'static str {
    match sound {
        MenuSound::MenuOpens => "menu-opens",
        MenuSound::CursorMoved => "cursor-moved",
        MenuSound::ChoiceMade => "choice-made",
        MenuSound::Selected => "selected",
    }
}

fn compare<T: PartialEq + std::fmt::Debug>(
    failures: &mut Vec<String>,
    field: &str,
    expected: Option<&T>,
    actual: Option<&T>,
) {
    if let Some(expected) = expected
        && Some(expected) != actual
    {
        failures.push(format!("{field}: expected {expected:?}, got {actual:?}"));
    }
}

fn goes_on(frame: Option<&FileSelectReport>) -> bool {
    let Some(report) = frame else {
        return false;
    };
    report.frame == FrameOfWork::GoesOn
}

fn check_reports(failures: &mut Vec<String>, after: &After, reports: &[FileSelectReport]) {
    let expected = after.requests.clone().unwrap_or_default();
    let actual: Vec<String> = reports
        .iter()
        .flat_map(|report| report.sounds.iter())
        .map(|&sound| sound_name(sound).to_owned())
        .collect();
    compare(failures, "requests", Some(&expected), Some(&actual));
    compare(
        failures,
        "frame_goes_on",
        Some(&after.frame_goes_on.unwrap_or(false)),
        Some(&goes_on(reports.last())),
    );
    let first = match reports {
        [first, _second] => Some(first),
        _ => None,
    };
    compare(
        failures,
        "first_goes_on",
        Some(&after.first_goes_on.unwrap_or(false)),
        Some(&goes_on(first)),
    );
}

fn check_state(failures: &mut Vec<String>, after: &After, state: &Flat) {
    compare(failures, "stage", after.stage.as_ref(), Some(&state.stage));
    compare(
        failures,
        "load_step",
        after.load_step.as_ref(),
        state.load_step.as_ref(),
    );
    compare(
        failures,
        "screen",
        after.screen.as_ref(),
        Some(&state.screen),
    );
    compare(
        failures,
        "cursor",
        after.cursor.as_ref(),
        state.cursor.as_ref(),
    );
    compare(
        failures,
        "offered",
        after.copy_and_clear.as_ref(),
        state.copy_and_clear.as_ref(),
    );
    compare(
        failures,
        "fade_wait",
        after.fade_wait.as_ref(),
        state.fade_wait.as_ref(),
    );
    compare(
        failures,
        "chosen",
        after.chosen.as_ref(),
        state.chosen.as_ref(),
    );
    compare(
        failures,
        "turn_left",
        after.turn_left.as_ref(),
        state.turn_left.as_ref(),
    );
}

fn check_played(
    failures: &mut Vec<String>,
    after: &After,
    reports: &[FileSelectReport],
    state: FileSelectState,
) {
    check_reports(failures, after, reports);
    check_state(failures, after, &flat(state));
}

fn run_from(vector: &Vector, before: &Before, save: &SaveAnswer) -> Vec<String> {
    let mut state = state(before);
    let result = frame_end(&mut state, frame_end_of(vector), save, &rules(vector));
    let mut failures = Vec::new();
    match (result, vector.after.unsupported.unwrap_or(false)) {
        (Err(UnsupportedWayOut(_)), true) => {}
        (Err(UnsupportedWayOut(way)), false) => failures.push(format!("unsupported after {way:?}")),
        (Ok(_), true) => failures.push("expected unsupported".to_owned()),
        (Ok(reports), false) => check_played(&mut failures, &vector.after, &reports, state),
    }
    failures
}

fn run_from_title(vector: &Vector, title: &str, save: &SaveAnswer) -> Vec<String> {
    let title = TitleState {
        stage: title_stage(title),
        screen: screen(vector.title_screen.as_ref().expect("the title's screen")),
    };
    let beginning = begin_after_title(&title, frame_end_of(vector), save, &rules(vector));
    let mut failures = Vec::new();
    match (beginning, vector.after.begun.unwrap_or(true)) {
        (Beginning::TitleStillOn, false) => {}
        (Beginning::TitleStillOn, true) => {
            failures.push("file select did not begin".to_owned());
        }
        (Beginning::Begun { .. }, false) => failures.push("file select began".to_owned()),
        (Beginning::Begun { state, reports }, true) => {
            check_played(&mut failures, &vector.after, &reports, state);
        }
    }
    failures
}

fn run(vector: &Vector) -> Vec<String> {
    let empty = SaveAnswer::default();
    let save = vector.input.as_ref().unwrap_or(&empty);
    match (&vector.before, &vector.title) {
        (Some(before), None) => run_from(vector, before, save),
        (None, Some(title)) => run_from_title(vector, title, save),
        _ => panic!("{}: one of before and title", vector.id),
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-file-select").unwrap())
        .expect("the vector file reads")
        .vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let failures: Vec<String> = vectors
        .iter()
        .flat_map(|vector| {
            assert!(
                ["recorded", "constructed"].contains(&vector.source.as_str()),
                "{}: unknown source {}",
                vector.id,
                vector.source
            );
            run(vector)
                .into_iter()
                .map(move |failure| format!("{}: {failure}", vector.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_cursor_entry_has_a_vector() {
    let exercised = vectors()
        .iter()
        .any(|vector| vector.entries.iter().any(|name| name == "CursorMoves"));
    assert!(exercised, "CursorMoves has no vector");
}

#[test]
fn a_helmet_turn_starts_with_its_full_count_and_expires_at_one() {
    #[derive(Serialize, Deserialize)]
    struct SavedTurn {
        turn: TurnLeft,
    }

    const FIRST: HelmetTurn = HelmetTurn::new(1).unwrap();
    const LONGEST: HelmetTurn = HelmetTurn::new(u8::MAX).unwrap();
    assert_eq!(HelmetTurn::new(0), None);
    assert_eq!(TurnLeft::new(0), None);
    assert_eq!(TurnLeft::whole(FIRST).counted_down(), None);
    let turn = TurnLeft::whole(LONGEST);
    assert_eq!(turn.counted_down().map(TurnLeft::get), Some(254));
    let text = toml::to_string(&SavedTurn { turn }).unwrap();
    assert_eq!(text.trim(), "turn = 255");
    assert_eq!(toml::from_str::<SavedTurn>(&text).unwrap().turn, turn);
    assert!(toml::from_str::<SavedTurn>("turn = 0").is_err());
    assert!(toml::from_str::<SavedTurn>("turn = 256").is_err());
}
