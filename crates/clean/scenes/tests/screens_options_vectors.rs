#![cfg(test)]

mod menu_frames;
mod menu_offers;
mod support;

use std::fmt;

use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{self, FileEdits, MenuItem, MenuPhase};
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::menu::FrameEnd;
use scenes::options::OptionsState;
use scenes::options::{
    BlockSize, DissolveCursor, Dissolving, LoadStep, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
use scenes::options::{FileStart, LoadWorkEnd, MenuBegins, begin, step};
use serde::Deserialize;
use sound::EffectOffer;
use support::Support;
use types::file_select::Slot;
use types::options::{FileBegins, Language, Settings, SpecialSetting};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    work_cut_vector: vector_file::NonEmpty<WorkCutVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkCutVector {
    id: String,
    #[serde(rename = "source")]
    _source: String,
    #[serde(rename = "entries")]
    _entries: Vec<String>,
    before: Before,
    cuts: vector_file::NonEmpty<WorkCut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkCut {
    load_work_end: LoadOpportunity,
    report: LoadWorkEnd,
    expect: After,
}

#[derive(Deserialize)]
enum LoadOpportunity {
    EndAdmitted,
    Holds,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Option<Before>,
    file_select: Option<String>,
    finished: u8,
    #[serde(default)]
    pressed: Vec<Vec<String>>,
    #[serde(default)]
    input: Input,
    after: After,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct After {
    support: Support,
    beginning: Option<OptionsBeginning>,
    #[serde(default)]
    requests: Vec<String>,
    stage: Option<String>,
    load_step: Option<LoadStep>,
    screen: Option<ScreenRow>,
    cursor: Option<String>,
    mosaic: Option<u8>,
    begins: Option<String>,
    language: Option<Language>,
    moonwalk: Option<SpecialSetting>,
    weapon_reset: Option<SpecialSetting>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum OptionsBeginning {
    Begun,
    FileSelectStays,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum StartRequest {
    Starts,
    NoWay,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Input {
    begins: Option<String>,
    start: Option<StartRequest>,
    language: Option<Language>,
    moonwalk: Option<SpecialSetting>,
    weapon_reset: Option<SpecialSetting>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    stage: String,
    load_step: Option<LoadStep>,
    screen: ScreenRow,
    cursor: Option<String>,
    mosaic: Option<u8>,
    begins: Option<String>,
    language: Option<Language>,
    moonwalk: Option<SpecialSetting>,
    weapon_reset: Option<SpecialSetting>,
}

fn vectors() -> VectorFile {
    vector_file::load("screens-options").expect("the vector file reads")
}

fn level(number: u8) -> Level {
    Level::new(number).expect("a level 0 to 15")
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
        let found = match self.light.as_str() {
            "blank" => Some(ScreenLight::Blank(level(self.level))),
            "lit" => Some(ScreenLight::Lit(level(self.level))),
            _ => None,
        };
        assert_ne!(found, None, "unknown screen {}", self.light);
        found.expect("unknown screen")
    }
}

const OPTIONS_START_GAME: &str = "start-game";
const OPTIONS_ENGLISH_TEXT: &str = "english";
const OPTIONS_JAPANESE_TEXT: &str = "japanese";
const OPTIONS_CONTROLLER_SETTINGS: &str = "controls";
const OPTIONS_SPECIAL_SETTINGS: &str = "special";

fn options_item(name: &str) -> OptionsItem {
    let found = match name {
        OPTIONS_START_GAME => Some(OptionsItem::StartGame),
        OPTIONS_ENGLISH_TEXT => Some(OptionsItem::EnglishText),
        OPTIONS_JAPANESE_TEXT => Some(OptionsItem::JapaneseText),
        OPTIONS_CONTROLLER_SETTINGS => Some(OptionsItem::ControllerSettings),
        OPTIONS_SPECIAL_SETTINGS => Some(OptionsItem::SpecialSettings),
        _ => None,
    };
    assert_ne!(found, None, "unknown options item {name}");
    found.expect("unknown options item")
}

fn options_item_name(item: OptionsItem) -> String {
    match item {
        OptionsItem::StartGame => OPTIONS_START_GAME,
        OptionsItem::EnglishText => OPTIONS_ENGLISH_TEXT,
        OptionsItem::JapaneseText => OPTIONS_JAPANESE_TEXT,
        OptionsItem::ControllerSettings => OPTIONS_CONTROLLER_SETTINGS,
        OptionsItem::SpecialSettings => OPTIONS_SPECIAL_SETTINGS,
    }
    .to_owned()
}

const SPECIAL_WEAPON_RESET: &str = "weapon-reset";
const SPECIAL_MOONWALK: &str = "moonwalk";
const SPECIAL_END: &str = "end";

fn special_item(name: &str) -> SpecialItem {
    let found = match name {
        SPECIAL_WEAPON_RESET => Some(SpecialItem::WeaponReset),
        SPECIAL_MOONWALK => Some(SpecialItem::Moonwalk),
        SPECIAL_END => Some(SpecialItem::End),
        _ => None,
    };
    assert_ne!(found, None, "unknown special item {name}");
    found.expect("unknown special item")
}

fn special_item_name(item: SpecialItem) -> String {
    match item {
        SpecialItem::WeaponReset => SPECIAL_WEAPON_RESET,
        SpecialItem::Moonwalk => SPECIAL_MOONWALK,
        SpecialItem::End => SPECIAL_END,
    }
    .to_owned()
}

const DISSOLVE_START_GAME: &str = "start-game";
const DISSOLVE_SPECIAL_SETTINGS: &str = "special";
const DISSOLVE_CONTROLLER_SETTINGS: &str = "controls";

fn dissolve_cursor(name: &str) -> DissolveCursor {
    let found = match name {
        DISSOLVE_START_GAME => Some(DissolveCursor::StartGame),
        DISSOLVE_SPECIAL_SETTINGS => Some(DissolveCursor::SpecialSettings),
        DISSOLVE_CONTROLLER_SETTINGS => Some(DissolveCursor::ControllerSettings),
        _ => None,
    };
    assert_ne!(found, None, "unknown dissolve destination {name}");
    found.expect("unknown dissolve destination")
}

fn dissolve_cursor_name(cursor: DissolveCursor) -> String {
    match cursor {
        DissolveCursor::StartGame => DISSOLVE_START_GAME,
        DissolveCursor::SpecialSettings => DISSOLVE_SPECIAL_SETTINGS,
        DissolveCursor::ControllerSettings => DISSOLVE_CONTROLLER_SETTINGS,
    }
    .to_owned()
}

const START_INTRO: &str = "intro";
const START_ESCAPE: &str = "ceres-escape";
const START_CERES_ARRIVAL: &str = "ceres-arrival";
const START_IN_PLAY: &str = "play";

fn file_begins(name: &str) -> FileBegins {
    let found = match name {
        START_INTRO => Some(FileBegins::Intro),
        START_ESCAPE => Some(FileBegins::Escape),
        START_CERES_ARRIVAL => Some(FileBegins::CeresArrival),
        START_IN_PLAY => Some(FileBegins::InPlay),
        _ => None,
    };
    assert_ne!(found, None, "unknown file beginning {name}");
    found.expect("unknown file beginning")
}

fn file_begins_name(begins: FileBegins) -> String {
    match begins {
        FileBegins::Intro => START_INTRO,
        FileBegins::Escape => START_ESCAPE,
        FileBegins::CeresArrival => START_CERES_ARRIVAL,
        FileBegins::InPlay => START_IN_PLAY,
    }
    .to_owned()
}

const EXIT_INTRO_BEGINS: &str = "intro-begins";
const EXIT_ESCAPE_BEGINS: &str = "escape-begins";
const EXIT_CERES_BEGINS: &str = "ceres-begins";
const EXIT_PLAY_CONTINUES: &str = "play-continues";
const EXIT_FILE_SELECT: &str = "file-select-again";
const EXIT_CONTROLS_BEGIN: &str = "controls-begin";

fn way_out(name: &str) -> WayOut {
    let found = match name {
        EXIT_INTRO_BEGINS => Some(WayOut::IntroBegins),
        EXIT_ESCAPE_BEGINS => Some(WayOut::EscapeBegins),
        EXIT_CERES_BEGINS => Some(WayOut::CeresBegins),
        EXIT_PLAY_CONTINUES => Some(WayOut::PlayContinues),
        EXIT_FILE_SELECT => Some(WayOut::FileSelectAgain),
        EXIT_CONTROLS_BEGIN => Some(WayOut::ControlsBegin),
        _ => None,
    };
    assert_ne!(found, None, "unknown stage {name}");
    found.expect("unknown stage")
}

fn way_out_name(way_out: WayOut) -> String {
    match way_out {
        WayOut::IntroBegins => EXIT_INTRO_BEGINS,
        WayOut::EscapeBegins => EXIT_ESCAPE_BEGINS,
        WayOut::CeresBegins => EXIT_CERES_BEGINS,
        WayOut::PlayContinues => EXIT_PLAY_CONTINUES,
        WayOut::FileSelectAgain => EXIT_FILE_SELECT,
        WayOut::ControlsBegin => EXIT_CONTROLS_BEGIN,
    }
    .to_owned()
}

fn reported_begins(input: &Input) -> FileBegins {
    let Some(name) = input.begins.as_deref() else {
        return FileBegins::Intro;
    };
    file_begins(name)
}

fn file_start(input: &Input) -> FileStart {
    if input.start == Some(StartRequest::NoWay) {
        FileStart::NoWay
    } else {
        FileStart::Starts(Settings {
            language: input.language.unwrap_or(Language::English),
            weapon_reset: input.weapon_reset.unwrap_or(SpecialSetting::Off),
            moonwalk: input.moonwalk.unwrap_or(SpecialSetting::Off),
        })
    }
}

fn file_select_stage(name: &str) -> FileSelectStage {
    let known = match name {
        "options-begin" => Some(MenuPhase::Out(file_select::WayOut::OptionsBegin)),
        "title-returns" => Some(MenuPhase::Out(file_select::WayOut::TitleReturns)),
        "leaving" => Some(MenuPhase::Leaving),
        _ => None,
    };
    assert_ne!(known, None, "unknown file select stage {name}");
    let phase = known.expect("unknown file select stage");
    FileSelectStage::Menu(MenuState {
        phase,
        cursor: MenuItem::File(Slot::First),
        file_edits: FileEdits::Offered,
        fade_wait: FadeCount::ZERO,
    })
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let finished = usize::from(vector.finished);
    let unpressed = finished.checked_sub(vector.pressed.len());
    assert_ne!(
        unpressed, None,
        "{}: a list of buttons for each finished frame",
        vector.id
    );
    menu_frames::frame_end(&vector.id, finished, &vector.pressed)
}

fn before_state(before: &Before) -> OptionsState {
    OptionsState {
        stage: before_stage(before),
        screen: before.screen.screen(),
        settings: Settings {
            language: before.language.unwrap_or(Language::English),
            weapon_reset: before.weapon_reset.unwrap_or(SpecialSetting::Off),
            moonwalk: before.moonwalk.unwrap_or(SpecialSetting::Off),
        },
    }
}

fn before_stage(before: &Before) -> OptionsStage {
    let dissolving = || Dissolving {
        cursor: dissolve_cursor(before_cursor(before)),
        blocks: BlockSize::new(before.mosaic.expect("a block size while dissolving"))
            .expect("a block size 0 to 15"),
    };
    match before.stage.as_str() {
        "loading" => OptionsStage::Loading(before.load_step.unwrap_or(LoadStep::First)),
        "brightening" => OptionsStage::Brightening(options_item(before_cursor(before))),
        "choosing" => OptionsStage::Choosing(options_item(before_cursor(before))),
        "special" => OptionsStage::Special(special_item(before_cursor(before))),
        "dissolving-out" => OptionsStage::DissolvingOut(dissolving()),
        "dissolving-in" => OptionsStage::DissolvingIn(dissolving()),
        "leaving" => OptionsStage::Leaving {
            cursor: options_item(before_cursor(before)),
            begins: file_begins(before.begins.as_deref().expect("how the file begins")),
        },
        "returning" => OptionsStage::Returning(options_item(before_cursor(before))),
        other => OptionsStage::HandedOn(way_out(other)),
    }
}

fn before_cursor(before: &Before) -> &str {
    before.cursor.as_deref().expect("a cursor for this stage")
}

fn screen_row(screen: ScreenLight) -> ScreenRow {
    match screen {
        ScreenLight::Blank(level) => ScreenRow {
            light: "blank".to_owned(),
            level: level.get(),
        },
        ScreenLight::Lit(level) => ScreenRow {
            light: "lit".to_owned(),
            level: level.get(),
        },
    }
}

fn observed(state: OptionsState) -> After {
    stage_observed(state.stage, common_after(state))
}

fn common_after(state: OptionsState) -> After {
    let settings = state.settings;
    After {
        support: Support::Supported,
        beginning: None,
        requests: Vec::new(),
        stage: None,
        load_step: None,
        screen: Some(screen_row(state.screen)),
        cursor: None,
        mosaic: None,
        begins: None,
        language: Some(settings.language),
        moonwalk: Some(settings.moonwalk),
        weapon_reset: Some(settings.weapon_reset),
    }
}

fn stage_observed(stage: OptionsStage, common: After) -> After {
    match stage {
        OptionsStage::Loading(load_step) => identified(
            "loading".to_owned(),
            None,
            After {
                load_step: Some(load_step),
                ..common
            },
        ),
        OptionsStage::Brightening(item) => identified(
            "brightening".to_owned(),
            Some(options_item_name(item)),
            common,
        ),
        OptionsStage::Choosing(item) => {
            identified("choosing".to_owned(), Some(options_item_name(item)), common)
        }
        OptionsStage::Special(item) => {
            identified("special".to_owned(), Some(special_item_name(item)), common)
        }
        OptionsStage::DissolvingOut(dissolving) => identified(
            "dissolving-out".to_owned(),
            Some(dissolve_cursor_name(dissolving.cursor)),
            After {
                mosaic: Some(dissolving.blocks.get()),
                ..common
            },
        ),
        OptionsStage::DissolvingIn(dissolving) => identified(
            "dissolving-in".to_owned(),
            Some(dissolve_cursor_name(dissolving.cursor)),
            After {
                mosaic: Some(dissolving.blocks.get()),
                ..common
            },
        ),
        OptionsStage::Leaving { cursor, begins } => identified(
            "leaving".to_owned(),
            Some(options_item_name(cursor)),
            After {
                begins: Some(file_begins_name(begins)),
                ..common
            },
        ),
        OptionsStage::Returning(item) => identified(
            "returning".to_owned(),
            Some(options_item_name(item)),
            common,
        ),
        OptionsStage::HandedOn(way_out) => identified(way_out_name(way_out), None, common),
    }
}

fn identified(stage: String, cursor: Option<String>, common: After) -> After {
    After {
        stage: Some(stage),
        cursor,
        ..common
    }
}

fn differing_field<T: PartialEq + core::fmt::Debug>(
    key: &str,
    expected: Option<&T>,
    actual: Option<&T>,
) -> Option<String> {
    let wanted = expected?;
    if actual == Some(wanted) {
        None
    } else {
        Some(format!("{key}: expected {wanted:?}, got {actual:?}"))
    }
}

#[derive(Debug, PartialEq)]
struct PlayedOptions {
    state: OptionsState,
    sounds: Vec<EffectOffer>,
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Played(PlayedOptions),
    Unsupported,
    NotBegun,
}

fn outcome(vector: &Vector) -> Outcome {
    let frame_end = frame_end(vector);
    let found = match (&vector.before, &vector.file_select) {
        (Some(before), None) => Some({
            let mut state = before_state(before);
            let Ok(sounds) = step(&mut state, frame_end, reported_begins(&vector.input)) else {
                return Outcome::Unsupported;
            };
            Outcome::Played(PlayedOptions { state, sounds })
        }),
        (None, Some(stage)) => Some({
            match begin(
                file_select_stage(stage),
                file_start(&vector.input),
                frame_end,
            ) {
                MenuBegins::Begun(begun) => Outcome::Played(PlayedOptions {
                    state: begun,
                    sounds: Vec::new(),
                }),
                MenuBegins::NotYet => Outcome::NotBegun,
                MenuBegins::Unstartable => Outcome::Unsupported,
            }
        }),
        _ => None,
    };
    assert_ne!(
        found, None,
        "{}: either `before` or `file_select`",
        vector.id
    );
    found.expect("either `before` or `file_select`")
}

fn differences(vector: &Vector) -> Vec<String> {
    let after = &vector.after;
    let support = after.support;
    let beginning = after.beginning.unwrap_or(OptionsBeginning::Begun);
    match (outcome(vector), support, beginning) {
        (Outcome::Unsupported, Support::Unsupported, OptionsBeginning::Begun)
        | (Outcome::NotBegun, Support::Supported, OptionsBeginning::FileSelectStays) => Vec::new(),
        (Outcome::Played(played), Support::Supported, OptionsBeginning::Begun) => {
            played_differences(played, after)
        }
        (Outcome::Played(PlayedOptions { state, .. }), ..) => Vec::from([format!(
            "support {support:?}, beginning {beginning:?}, got the State {state:?}"
        )]),
        (Outcome::Unsupported | Outcome::NotBegun, ..) => Vec::from([format!(
            "support {support:?}, beginning {beginning:?}, got neither"
        )]),
    }
}

fn played_differences(
    PlayedOptions { state, sounds }: PlayedOptions,
    after: &After,
) -> Vec<String> {
    let expected_sounds = menu_offers::expected(&after.requests);
    let requests = if expected_sounds == sounds {
        None
    } else {
        Some(format!(
            "requests: expected {expected_sounds:?}, got {sounds:?}"
        ))
    };
    requests
        .into_iter()
        .chain(state_differences(state, after).into_iter().flatten())
        .collect()
}

fn state_differences(state: OptionsState, after: &After) -> [Option<String>; 9] {
    let seen = observed(state);
    [
        differing_field("stage", after.stage.as_ref(), seen.stage.as_ref()),
        differing_field(
            "load_step",
            after.load_step.as_ref(),
            seen.load_step.as_ref(),
        ),
        differing_field("screen", after.screen.as_ref(), seen.screen.as_ref()),
        differing_field("cursor", after.cursor.as_ref(), seen.cursor.as_ref()),
        differing_field("mosaic", after.mosaic.as_ref(), seen.mosaic.as_ref()),
        differing_field("begins", after.begins.as_ref(), seen.begins.as_ref()),
        differing_field("japanese", after.language.as_ref(), seen.language.as_ref()),
        differing_field("moonwalk", after.moonwalk.as_ref(), seen.moonwalk.as_ref()),
        differing_field(
            "weapon_reset",
            after.weapon_reset.as_ref(),
            seen.weapon_reset.as_ref(),
        ),
    ]
}

#[test]
fn the_options_load_work_cuts_report_the_reached_end() {
    let work = vectors().work_cut_vector;
    for vector in work {
        let mut state = before_state(&vector.before);
        for cut in vector.cuts {
            let report = match cut.load_work_end {
                LoadOpportunity::EndAdmitted => state.end_load_work(),
                LoadOpportunity::Holds => LoadWorkEnd::NoWork,
            };
            assert_eq!(report, cut.report, "{}", vector.id);
            let differences: Vec<String> = state_differences(state, &cut.expect)
                .into_iter()
                .flatten()
                .collect();
            assert_eq!(differences.len(), 0, "{}: {differences:?}", vector.id);
        }
    }
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(vectors().vector.iter().map(checked_case))
        .expect("every vector case passes");
}

fn checked_case(vector: &Vector) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    vector_file::case_result(&vector.id, &differences(vector))
}

#[test]
fn every_vector_names_its_entries() {
    for vector in vectors().vector {
        assert_ne!(vector.entries.len(), 0, "{}: names its entries", vector.id);
    }
}

#[test]
fn saved_special_settings_preserve_each_switch() {
    for (weapon_reset, moonwalk) in [
        (SpecialSetting::Off, SpecialSetting::Off),
        (SpecialSetting::Off, SpecialSetting::On),
        (SpecialSetting::On, SpecialSetting::Off),
        (SpecialSetting::On, SpecialSetting::On),
    ] {
        let settings: Settings = toml::from_str(&format!(
            "language = 'English'\nweapon_reset = '{weapon_reset:?}'\nmoonwalk = '{moonwalk:?}'"
        ))
        .expect("saved player settings");
        assert_eq!(settings.weapon_reset, weapon_reset);
        assert_eq!(settings.moonwalk, moonwalk);
        let saved = toml::to_string(&settings).expect("both switches save");
        assert_eq!(
            toml::from_str::<Settings>(&saved).expect("both switches load"),
            settings
        );
    }
}
