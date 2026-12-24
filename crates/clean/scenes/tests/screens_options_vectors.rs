#![cfg(test)]

mod menu_offers;
mod support;

use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{self, CopyAndClear, MenuItem, MenuPhase};
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::menu::FrameEnd;
use scenes::options::OptionsState;
use scenes::options::{
    BlockSize, DissolveCursor, Dissolving, LoadStep, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
use scenes::options::{FileStart, LoadWorkEnd, MenuBegins, begin, end_load_work, step};
use serde::Deserialize;
use sound::EffectOffer;
use support::Support;
use types::file_select::Slot;
use types::options::{FileBegins, Language, Settings, SpecialSetting};
use types::{ControllerButton, Set};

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

#[derive(Deserialize, Default, Debug, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct After {
    #[serde(default)]
    support: Support,
    beginning: Option<OptionsBeginning>,
    #[serde(default)]
    requests: Vec<String>,
    stage: Option<String>,
    load_step: Option<LoadStep>,
    screen: Option<(String, u8)>,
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
    #[serde(default)]
    language: Language,
    #[serde(default)]
    moonwalk: SpecialSetting,
    #[serde(default)]
    weapon_reset: SpecialSetting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    stage: String,
    load_step: Option<LoadStep>,
    screen: (String, u8),
    cursor: Option<String>,
    mosaic: Option<u8>,
    begins: Option<String>,
    #[serde(default)]
    language: Language,
    #[serde(default)]
    moonwalk: SpecialSetting,
    #[serde(default)]
    weapon_reset: SpecialSetting,
}

fn vectors() -> VectorFile {
    vector_file::load("screens-options").expect("the vector file reads")
}

fn level(number: u8) -> Level {
    Level::new(number).expect("a level 0 to 15")
}

fn screen((light, number): &(String, u8)) -> ScreenLight {
    match light.as_str() {
        "blank" => ScreenLight::Blank(level(*number)),
        "lit" => ScreenLight::Lit(level(*number)),
        other => panic!("unknown screen {other}"),
    }
}

const OPTIONS_START_GAME: &str = "start-game";
const OPTIONS_ENGLISH_TEXT: &str = "english";
const OPTIONS_JAPANESE_TEXT: &str = "japanese";
const OPTIONS_CONTROLLER_SETTINGS: &str = "controls";
const OPTIONS_SPECIAL_SETTINGS: &str = "special";

fn options_item(name: &str) -> OptionsItem {
    match name {
        OPTIONS_START_GAME => OptionsItem::StartGame,
        OPTIONS_ENGLISH_TEXT => OptionsItem::EnglishText,
        OPTIONS_JAPANESE_TEXT => OptionsItem::JapaneseText,
        OPTIONS_CONTROLLER_SETTINGS => OptionsItem::ControllerSettings,
        OPTIONS_SPECIAL_SETTINGS => OptionsItem::SpecialSettings,
        other => panic!("unknown options item {other}"),
    }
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
    match name {
        SPECIAL_WEAPON_RESET => SpecialItem::WeaponReset,
        SPECIAL_MOONWALK => SpecialItem::Moonwalk,
        SPECIAL_END => SpecialItem::End,
        other => panic!("unknown special item {other}"),
    }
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
    match name {
        DISSOLVE_START_GAME => DissolveCursor::StartGame,
        DISSOLVE_SPECIAL_SETTINGS => DissolveCursor::SpecialSettings,
        DISSOLVE_CONTROLLER_SETTINGS => DissolveCursor::ControllerSettings,
        other => panic!("unknown dissolve destination {other}"),
    }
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
    match name {
        START_INTRO => FileBegins::Intro,
        START_ESCAPE => FileBegins::Escape,
        START_CERES_ARRIVAL => FileBegins::CeresArrival,
        START_IN_PLAY => FileBegins::InPlay,
        other => panic!("unknown file beginning {other}"),
    }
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
    match name {
        EXIT_INTRO_BEGINS => WayOut::IntroBegins,
        EXIT_ESCAPE_BEGINS => WayOut::EscapeBegins,
        EXIT_CERES_BEGINS => WayOut::CeresBegins,
        EXIT_PLAY_CONTINUES => WayOut::PlayContinues,
        EXIT_FILE_SELECT => WayOut::FileSelectAgain,
        EXIT_CONTROLS_BEGIN => WayOut::ControlsBegin,
        other => panic!("unknown stage {other}"),
    }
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
            language: input.language,
            weapon_reset: input.weapon_reset,
            moonwalk: input.moonwalk,
        })
    }
}

fn file_select_stage(name: &str) -> FileSelectStage {
    let phase = match name {
        "options-begin" => MenuPhase::Out(file_select::WayOut::OptionsBegin),
        "title-returns" => MenuPhase::Out(file_select::WayOut::TitleReturns),
        "leaving" => MenuPhase::Leaving,
        other => panic!("unknown file select stage {other}"),
    };
    FileSelectStage::Menu(MenuState {
        phase,
        cursor: MenuItem::File(Slot::First),
        copy_and_clear: CopyAndClear::Offered,
        fade_wait: FadeCount::ZERO,
    })
}

fn pressed(names: Option<&Vec<String>>) -> Set<ControllerButton> {
    names
        .into_iter()
        .flatten()
        .map(|name| {
            let Some(button) = ControllerButton::from_name(name) else {
                panic!("unknown button {name}");
            };
            button
        })
        .collect()
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let finished = usize::from(vector.finished);
    assert!(
        vector.pressed.len() <= finished,
        "{}: a list of buttons for each finished frame",
        vector.id
    );
    let frame = |index: usize| pressed(vector.pressed.get(index));
    match finished {
        0 => FrameEnd::NoneFinished,
        1 => FrameEnd::OneFinished(frame(0)),
        2 => FrameEnd::TwoFinished([frame(0), frame(1)]),
        other => panic!("{}: {other} finished frames", vector.id),
    }
}

fn before_state(before: &Before) -> OptionsState {
    OptionsState {
        stage: before_stage(before),
        screen: screen(&before.screen),
        settings: Settings {
            language: before.language,
            weapon_reset: before.weapon_reset,
            moonwalk: before.moonwalk,
        },
    }
}

fn before_stage(before: &Before) -> OptionsStage {
    let cursor = || before.cursor.as_deref().expect("a cursor for this stage");
    let dissolving = || Dissolving {
        cursor: dissolve_cursor(cursor()),
        blocks: BlockSize::new(before.mosaic.expect("a block size while dissolving"))
            .expect("a block size 0 to 15"),
    };
    match before.stage.as_str() {
        "loading" => OptionsStage::Loading(before.load_step.unwrap_or(LoadStep::First)),
        "brightening" => OptionsStage::Brightening(options_item(cursor())),
        "choosing" => OptionsStage::Choosing(options_item(cursor())),
        "special" => OptionsStage::Special(special_item(cursor())),
        "dissolving-out" => OptionsStage::DissolvingOut(dissolving()),
        "dissolving-in" => OptionsStage::DissolvingIn(dissolving()),
        "leaving" => OptionsStage::Leaving {
            cursor: options_item(cursor()),
            begins: file_begins(before.begins.as_deref().expect("how the file begins")),
        },
        "returning" => OptionsStage::Returning(options_item(cursor())),
        other => OptionsStage::HandedOn(way_out(other)),
    }
}

fn observed(state: OptionsState) -> After {
    let (light, shown) = match state.screen {
        ScreenLight::Blank(level) => ("blank", level),
        ScreenLight::Lit(level) => ("lit", level),
    };
    let settings = state.settings;
    let common = After {
        screen: Some((light.to_owned(), shown.get())),
        language: Some(settings.language),
        moonwalk: Some(settings.moonwalk),
        weapon_reset: Some(settings.weapon_reset),
        ..After::default()
    };
    match state.stage {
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
        OptionsStage::DissolvingOut(dissolving) => {
            let mosaic = Some(dissolving.blocks.get());
            identified(
                "dissolving-out".to_owned(),
                Some(dissolve_cursor_name(dissolving.cursor)),
                After { mosaic, ..common },
            )
        }
        OptionsStage::DissolvingIn(dissolving) => {
            let mosaic = Some(dissolving.blocks.get());
            identified(
                "dissolving-in".to_owned(),
                Some(dissolve_cursor_name(dissolving.cursor)),
                After { mosaic, ..common },
            )
        }
        OptionsStage::Leaving { cursor, begins } => {
            let named_begin = Some(file_begins_name(begins));
            identified(
                "leaving".to_owned(),
                Some(options_item_name(cursor)),
                After {
                    begins: named_begin,
                    ..common
                },
            )
        }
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

struct PlayedOptions {
    state: OptionsState,
    sounds: Vec<EffectOffer>,
}

enum Outcome {
    Played(PlayedOptions),
    Unsupported,
    NotBegun,
}

fn outcome(vector: &Vector) -> Outcome {
    let frame_end = frame_end(vector);
    match (&vector.before, &vector.file_select) {
        (Some(before), None) => {
            let mut state = before_state(before);
            let Ok(sounds) = step(&mut state, frame_end, reported_begins(&vector.input)) else {
                return Outcome::Unsupported;
            };
            Outcome::Played(PlayedOptions { state, sounds })
        }
        (None, Some(stage)) => {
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
                MenuBegins::NoWayToStart => Outcome::Unsupported,
            }
        }
        _ => panic!("{}: either `before` or `file_select`", vector.id),
    }
}

fn differences(vector: &Vector) -> Vec<String> {
    let after = &vector.after;
    let support = after.support;
    let beginning = after.beginning.unwrap_or(OptionsBeginning::Begun);
    let PlayedOptions { state, sounds } = match (outcome(vector), support, beginning) {
        (Outcome::Unsupported, Support::Unsupported, OptionsBeginning::Begun)
        | (Outcome::NotBegun, Support::Supported, OptionsBeginning::FileSelectStays) => {
            return Vec::new();
        }
        (Outcome::Played(played), Support::Supported, OptionsBeginning::Begun) => played,
        (Outcome::Played(PlayedOptions { state, .. }), ..) => {
            return Vec::from([format!(
                "support {support:?}, beginning {beginning:?}, got the State {state:?}"
            )]);
        }
        (Outcome::Unsupported | Outcome::NotBegun, ..) => {
            return Vec::from([format!(
                "support {support:?}, beginning {beginning:?}, got neither"
            )]);
        }
    };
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
    let _ = vector_file::for_each_case(work, |vector| {
        let mut state = before_state(&vector.before);
        for cut in vector.cuts {
            let report = match cut.load_work_end {
                LoadOpportunity::EndAdmitted => end_load_work(&mut state),
                LoadOpportunity::Holds => LoadWorkEnd::NoWork,
            };
            assert_eq!(report, cut.report, "{}", vector.id);
            let differences: Vec<String> = state_differences(state, &cut.expect)
                .into_iter()
                .flatten()
                .collect();
            assert!(differences.is_empty(), "{}: {differences:?}", vector.id);
        }
    })
    .expect("the vector suite contains cases");
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(vectors().vector.iter().map(|vector| {
        vector_file::check_source(&vector.id, &vector.source)
            .expect("the case source is recognized");
        vector_file::case_result(&vector.id, &differences(vector))
    }))
    .expect("every vector case passes");
}

#[test]
fn every_vector_names_its_entries() {
    for vector in vectors().vector {
        assert!(
            !vector.entries.is_empty(),
            "{}: names its entries",
            vector.id
        );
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
