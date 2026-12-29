#![cfg(test)]

mod menu_offers;
mod support;

use std::fmt;

use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{
    Beginning, FileSelectReport, FrameOfWork, Rules, SaveMemory, UnsupportedWayOut,
    begin_after_title, frame_end,
};
use scenes::file_select::{CopyAndClear, HelmetTurn, MenuItem, MenuPhase, TurnLeft, WayOut};
use scenes::file_select::{FileSelectStage, FileSelectState, MenuPace, MenuState};
use scenes::menu::FrameEnd;
use scenes::title::{DemoCountdown, TitleStage, TitleState};
use serde::{Deserialize, Serialize};
use support::Support;
use types::file_select::{LoadStep, Slot};
use types::{ControllerButton, Set};

const LOAD_ENDING_STEP: u8 = 4;
const UNSTATED_OFFER: CopyAndClear = CopyAndClear::NotOffered;
const UNSTATED_WAIT: FadeCount = FadeCount::ZERO;
const UNSTATED_COUNTDOWN: DemoCountdown = DemoCountdown::RAN_OUT;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    rules: Option<RulesOverride>,
    before: Option<Before>,
    title: Option<String>,
    title_screen: Option<ScreenRow>,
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
    screen: ScreenRow,
    cursor: Option<String>,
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
    screen: Option<ScreenRow>,
    cursor: Option<String>,
    copy_and_clear: Option<CopyAndClear>,
    fade_wait: Option<u16>,
    chosen: Option<String>,
    turn_left: Option<u8>,
    requests: Option<Vec<String>>,
    frame: Option<FrameOfWork>,
    first_frame: Option<FrameOfWork>,
    #[serde(default)]
    support: Support,
    beginning: Option<FileSelectBeginning>,
}

#[derive(Clone, Copy, Deserialize)]
enum FileSelectBeginning {
    TitleStillOn,
    Begun,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SaveAnswer {
    last_slot: Option<String>,
    files: Vec<String>,
}

impl SaveMemory for SaveAnswer {
    fn files(&self) -> Set<Slot> {
        self.files.iter().map(|name| slot(name)).collect()
    }

    fn last_chosen(&self) -> Option<Slot> {
        self.last_slot.as_deref().map(slot)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Flat {
    stage: String,
    load_step: Option<u8>,
    screen: ScreenRow,
    cursor: Option<String>,
    copy_and_clear: Option<CopyAndClear>,
    fade_wait: Option<u16>,
    chosen: Option<String>,
    turn_left: Option<u8>,
}

const SLOT_FIRST: &str = "slot-a";
const SLOT_SECOND: &str = "slot-b";
const SLOT_THIRD: &str = "slot-c";

fn slot(name: &str) -> Slot {
    let found = match name {
        SLOT_FIRST => Some(Slot::First),
        SLOT_SECOND => Some(Slot::Second),
        SLOT_THIRD => Some(Slot::Third),
        _ => None,
    };
    assert_ne!(found, None, "unknown slot {name}");
    found.expect("unknown slot")
}

fn slot_name(slot: Slot) -> String {
    match slot {
        Slot::First => SLOT_FIRST,
        Slot::Second => SLOT_SECOND,
        Slot::Third => SLOT_THIRD,
    }
    .to_owned()
}

const MENU_ITEM_COPY: &str = "copy";
const MENU_ITEM_CLEAR: &str = "clear";
const MENU_ITEM_EXIT: &str = "exit";

fn item(name: &str) -> MenuItem {
    match name {
        MENU_ITEM_COPY => MenuItem::Copy,
        MENU_ITEM_CLEAR => MenuItem::Clear,
        MENU_ITEM_EXIT => MenuItem::Exit,
        other => MenuItem::File(slot(other)),
    }
}

fn item_name(item: MenuItem) -> String {
    match item {
        MenuItem::File(slot) => slot_name(slot),
        MenuItem::Copy => MENU_ITEM_COPY.to_owned(),
        MenuItem::Clear => MENU_ITEM_CLEAR.to_owned(),
        MenuItem::Exit => MENU_ITEM_EXIT.to_owned(),
    }
}

#[derive(Deserialize, PartialEq, Eq)]
struct ScreenRow {
    light: String,
    level: u8,
}

impl fmt::Debug for ScreenRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("")
            .field(&self.light)
            .field(&self.level)
            .finish()
    }
}

impl ScreenRow {
    fn screen(&self) -> ScreenLight {
        let brightness = Level::new(self.level).expect("a level 0 to 15");
        let found = match self.light.as_str() {
            "blank" => Some(ScreenLight::Blank(brightness)),
            "lit" => Some(ScreenLight::Lit(brightness)),
            _ => None,
        };
        assert_ne!(found, None, "unknown screen {}", self.light);
        found.expect("unknown screen")
    }

    fn of(screen: ScreenLight) -> Self {
        match screen {
            ScreenLight::Blank(level) => Self {
                light: "blank".to_owned(),
                level: level.get(),
            },
            ScreenLight::Lit(level) => Self {
                light: "lit".to_owned(),
                level: level.get(),
            },
        }
    }
}

struct MenuPhaseObservation {
    stage: String,
    load_step: Option<u8>,
    chosen: Option<String>,
    turn_left: Option<u8>,
}

impl MenuPhaseObservation {
    fn stage(stage: String) -> Self {
        Self {
            stage,
            load_step: None,
            chosen: None,
            turn_left: None,
        }
    }

    fn of(phase: MenuPhase) -> Self {
        match phase {
            MenuPhase::LoadEnding => Self {
                load_step: Some(LOAD_ENDING_STEP),
                ..Self::stage("loading".to_owned())
            },
            MenuPhase::Brightening => Self::stage("brightening".to_owned()),
            MenuPhase::Choosing => Self::stage("choosing".to_owned()),
            MenuPhase::Confirming { chosen, turn_left } => Self {
                chosen: Some(slot_name(chosen)),
                turn_left: Some(turn_left.get()),
                ..Self::stage("confirming".to_owned())
            },
            MenuPhase::Leaving => Self::stage("leaving".to_owned()),
            MenuPhase::Out(way) => Self::stage(way_out_name(way)),
        }
    }
}

fn load_step(step: u8) -> LoadStep {
    let found = match step {
        0 => Some(LoadStep::Step0),
        1 => Some(LoadStep::Step1),
        2 => Some(LoadStep::Step2),
        3 => Some(LoadStep::Step3),
        _ => None,
    };
    assert_ne!(found, None, "no load step {step} before the menu");
    found.expect("no load step before the menu")
}

const fn load_step_number(step: LoadStep) -> u8 {
    match step {
        LoadStep::Step0 => 0,
        LoadStep::Step1 => 1,
        LoadStep::Step2 => 2,
        LoadStep::Step3 => 3,
    }
}

const EXIT_OPTIONS_BEGIN: &str = "options-begin";
const EXIT_TITLE_RETURNS: &str = "title-returns";
const EXIT_COPY_BEGINS: &str = "copy-begins";
const EXIT_CLEAR_BEGINS: &str = "clear-begins";

fn way_out(name: &str) -> Option<WayOut> {
    match name {
        EXIT_OPTIONS_BEGIN => Some(WayOut::OptionsBegin),
        EXIT_TITLE_RETURNS => Some(WayOut::TitleReturns),
        EXIT_COPY_BEGINS => Some(WayOut::CopyBegins),
        EXIT_CLEAR_BEGINS => Some(WayOut::ClearBegins),
        _ => None,
    }
}

fn way_out_name(way: WayOut) -> String {
    match way {
        WayOut::OptionsBegin => EXIT_OPTIONS_BEGIN,
        WayOut::TitleReturns => EXIT_TITLE_RETURNS,
        WayOut::CopyBegins => EXIT_COPY_BEGINS,
        WayOut::ClearBegins => EXIT_CLEAR_BEGINS,
    }
    .to_owned()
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
            let way = way_out(other);
            assert_ne!(way, None, "unknown stage {other}");
            MenuPhase::Out(way.expect("unknown stage"))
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
        ("loading", Some(step @ ..LOAD_ENDING_STEP)) => FileSelectStage::Loading(load_step(step)),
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
        screen: before.screen.screen(),
    }
}

fn title_stage(name: &str) -> TitleStage {
    let found = match name {
        "begun" => Some(TitleStage::Begun),
        "loading" => Some(TitleStage::Loading),
        "skip-dimming" => Some(TitleStage::SkipDimming),
        "preparing" => Some(TitleStage::Preparing),
        "brightening" => Some(TitleStage::Brightening),
        "title-screen" => Some(TitleStage::TitleScreen {
            countdown: UNSTATED_COUNTDOWN,
        }),
        "leaving" => Some(TitleStage::Leaving {
            countdown: UNSTATED_COUNTDOWN,
            next_dim: FadeCount::ONE,
        }),
        "opening-plays" => Some(TitleStage::OpeningPlays),
        "demo-begins" => Some(TitleStage::DemoBegins),
        "file-select-begins" => Some(TitleStage::FileSelectBegins),
        _ => None,
    };
    assert_ne!(found, None, "unknown title stage {name}");
    found.expect("unknown title stage")
}

fn flat(model: FileSelectState) -> Flat {
    let screen = ScreenRow::of(model.screen);
    match model.stage {
        FileSelectStage::Loading(step) => Flat {
            stage: "loading".to_owned(),
            load_step: Some(load_step_number(step)),
            screen,
            cursor: None,
            copy_and_clear: None,
            fade_wait: None,
            chosen: None,
            turn_left: None,
        },
        FileSelectStage::Menu(menu) => flat_menu(menu, screen),
    }
}

fn flat_menu(menu: MenuState, screen: ScreenRow) -> Flat {
    let MenuPhaseObservation {
        stage,
        load_step,
        chosen,
        turn_left,
    } = MenuPhaseObservation::of(menu.phase);
    Flat {
        stage,
        load_step,
        screen,
        cursor: Some(item_name(menu.cursor)),
        copy_and_clear: Some(menu.copy_and_clear),
        fade_wait: Some(menu.fade_wait.get()),
        chosen,
        turn_left,
    }
}

fn buttons(vector: &Vector, names: &[String]) -> Set<ControllerButton> {
    names
        .iter()
        .map(|name| button_named(vector, name))
        .collect()
}

fn button_named(vector: &Vector, name: &str) -> ControllerButton {
    let found = ControllerButton::from_name(name);
    assert_ne!(found, None, "{}: unknown button {name}", vector.id);
    found.expect("a known button")
}

fn frame_end_of(vector: &Vector) -> FrameEnd {
    let pressed = vector.pressed.as_deref().unwrap_or_default();
    let unpressed = usize::from(vector.finished).checked_sub(pressed.len());
    assert_ne!(
        unpressed, None,
        "{}: one list per finished frame",
        vector.id
    );
    let frame = |index: usize| {
        let Some(names) = pressed.get(index) else {
            return Set::default();
        };
        buttons(vector, names)
    };
    let found = match vector.finished {
        0 => Some(FrameEnd::NoneFinished),
        1 => Some(FrameEnd::OneFinished(frame(0))),
        2 => Some(FrameEnd::TwoFinished([frame(0), frame(1)])),
        _ => None,
    };
    assert_ne!(
        found, None,
        "{}: finished must be 0, 1 or 2, not {}",
        vector.id, vector.finished
    );
    found.expect("finished must be 0, 1 or 2, not")
}

fn rules(vector: &Vector) -> Rules {
    let reference = Rules::REFERENCE;
    match &vector.rules {
        Some(adjusted) => Rules {
            menu_pace: match adjusted.menu_pace {
                Some(pace) => MenuPace::new(pace).expect("a pace 1 to 256"),
                None => reference.menu_pace,
            },
            helmet_turn: match adjusted.helmet_turn {
                Some(turn) => HelmetTurn::new(turn).expect("a turn 1 to 255"),
                None => reference.helmet_turn,
            },
        },
        None => reference,
    }
}

fn compare<T: PartialEq + std::fmt::Debug>(
    field: &str,
    expected: Option<&T>,
    actual: Option<&T>,
) -> Option<String> {
    let wanted = expected?;
    if Some(wanted) == actual {
        None
    } else {
        Some(format!("{field}: expected {wanted:?}, got {actual:?}"))
    }
}

fn reported_frame(report: Option<&FileSelectReport>) -> FrameOfWork {
    let Some(observed) = report else {
        return FrameOfWork::Ends;
    };
    observed.frame
}

fn report_failures(after: &After, reports: &[FileSelectReport]) -> Vec<String> {
    let expected = menu_offers::expected(after.requests.as_deref().unwrap_or_default());
    let actual = Vec::from_iter(
        reports
            .iter()
            .flat_map(|report| report.sounds.iter().copied()),
    );
    let first = match reports {
        [first, _second] => Some(first),
        _ => None,
    };
    [
        compare("requests", Some(&expected), Some(&actual)),
        compare(
            "frame",
            Some(&after.frame.unwrap_or(FrameOfWork::Ends)),
            Some(&reported_frame(reports.last())),
        ),
        compare(
            "first_frame",
            Some(&after.first_frame.unwrap_or(FrameOfWork::Ends)),
            Some(&reported_frame(first)),
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn state_failures(after: &After, state: &Flat) -> Vec<String> {
    [
        compare("stage", after.stage.as_ref(), Some(&state.stage)),
        compare(
            "load_step",
            after.load_step.as_ref(),
            state.load_step.as_ref(),
        ),
        compare("screen", after.screen.as_ref(), Some(&state.screen)),
        compare("cursor", after.cursor.as_ref(), state.cursor.as_ref()),
        compare(
            "copy_and_clear",
            after.copy_and_clear.as_ref(),
            state.copy_and_clear.as_ref(),
        ),
        compare(
            "fade_wait",
            after.fade_wait.as_ref(),
            state.fade_wait.as_ref(),
        ),
        compare("chosen", after.chosen.as_ref(), state.chosen.as_ref()),
        compare(
            "turn_left",
            after.turn_left.as_ref(),
            state.turn_left.as_ref(),
        ),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn played_failures(
    after: &After,
    reports: &[FileSelectReport],
    state: FileSelectState,
) -> Vec<String> {
    report_failures(after, reports)
        .into_iter()
        .chain(state_failures(after, &flat(state)))
        .collect()
}

fn run_from(vector: &Vector, before: &Before, save: &SaveAnswer) -> Vec<String> {
    let mut state = state(before);
    let result = frame_end(&mut state, frame_end_of(vector), save, &rules(vector));
    match (result, vector.after.support) {
        (Err(UnsupportedWayOut(_)), Support::Unsupported) => Vec::new(),
        (Err(UnsupportedWayOut(way)), Support::Supported) => {
            Vec::from([format!("unsupported after {way:?}")])
        }
        (Ok(_), Support::Unsupported) => Vec::from(["expected unsupported".to_owned()]),
        (Ok(reports), Support::Supported) => played_failures(&vector.after, &reports, state),
    }
}

fn run_from_title(vector: &Vector, title: &str, save: &SaveAnswer) -> Vec<String> {
    let title_state = TitleState {
        stage: title_stage(title),
        screen: vector
            .title_screen
            .as_ref()
            .expect("the title's screen")
            .screen(),
    };
    let beginning = begin_after_title(&title_state, frame_end_of(vector), save, &rules(vector));
    match (
        beginning,
        vector.after.beginning.unwrap_or(FileSelectBeginning::Begun),
    ) {
        (Beginning::TitleStillOn, FileSelectBeginning::TitleStillOn) => Vec::new(),
        (Beginning::TitleStillOn, FileSelectBeginning::Begun) => {
            Vec::from(["file select did not begin".to_owned()])
        }
        (Beginning::Begun { .. }, FileSelectBeginning::TitleStillOn) => {
            Vec::from(["file select began".to_owned()])
        }
        (Beginning::Begun { state, reports }, FileSelectBeginning::Begun) => {
            played_failures(&vector.after, &reports, state)
        }
    }
}

fn run(vector: &Vector) -> Vec<String> {
    let empty = SaveAnswer::default();
    let save = vector.input.as_ref().unwrap_or(&empty);
    let found = match (&vector.before, &vector.title) {
        (Some(before), None) => Some(run_from(vector, before, save)),
        (None, Some(title)) => Some(run_from_title(vector, title, save)),
        _ => None,
    };
    assert_ne!(found, None, "{}: one of before and title", vector.id);
    found.expect("one of before and title")
}

fn vectors() -> vector_file::NonEmpty<Vector> {
    vector_file::load_vectors("screens-file-select").expect("the vector file reads")
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(vectors().iter().map(checked_case))
        .expect("every vector case passes");
}

fn checked_case(vector: &Vector) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    vector_file::case_result(&vector.id, &run(vector))
}

#[test]
fn the_cursor_entry_has_a_vector() {
    let exercised = vectors()
        .iter()
        .position(|vector| vector.entries.iter().any(|name| name == "CursorMoves"));
    assert_ne!(exercised, None, "CursorMoves has no vector");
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
    assert_ne!(
        toml::from_str::<SavedTurn>("turn = 0").err(),
        None,
        "zero helmet turns"
    );
    assert_ne!(
        toml::from_str::<SavedTurn>("turn = 256").err(),
        None,
        "helmet count overflows"
    );
}
