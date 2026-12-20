#![cfg(test)]

mod support;

use render::light::{FadeCount, Level, ScreenLight};
use scenes::file_select::{self, CopyAndClear, MenuItem, MenuPhase};
use scenes::file_select::{FileSelectStage, MenuState};
use scenes::menu::FrameEnd;
use scenes::options::OptionsState;
use scenes::options::{
    BlockSize, DissolveCursor, Dissolving, LoadStep, OptionsItem, OptionsStage, SpecialItem, WayOut,
};
use scenes::options::{FileStart, LoadWorkEnd, MenuBegins, MenuSound, begin, end_load_work, step};
use serde::{Deserialize, Deserializer};
use support::Support;
use types::file_select::Slot;
use types::options::{FileBegins, Language, Settings, SpecialSetting};
use types::{ControllerButton, Set};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    work_cut_vector: Vec<WorkCutVector>,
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
    cuts: Vec<WorkCut>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct WorkCut {
    load_work_end: LoadOpportunity,
    report: LoadWorkEnd,
    expect: After,
}

#[derive(Deserialize)]
#[serde(from = "bool")]
enum LoadOpportunity {
    EndAdmitted,
    Holds,
}

impl From<bool> for LoadOpportunity {
    fn from(admitted: bool) -> Self {
        if admitted {
            Self::EndAdmitted
        } else {
            Self::Holds
        }
    }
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
    unsupported: Support,
    begun: Option<bool>,
    #[serde(default)]
    requests: Vec<String>,
    stage: Option<String>,
    load_step: Option<u8>,
    screen: Option<(String, u8)>,
    cursor: Option<String>,
    mosaic: Option<u8>,
    begins: Option<String>,
    #[serde(default, rename = "japanese", deserialize_with = "optional_language")]
    language: Option<Language>,
    moonwalk: Option<SpecialSetting>,
    weapon_reset: Option<SpecialSetting>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Input {
    begins: Option<String>,
    start: Option<bool>,
    #[serde(default, rename = "japanese", deserialize_with = "language")]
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
    load_step: Option<u8>,
    screen: (String, u8),
    cursor: Option<String>,
    mosaic: Option<u8>,
    begins: Option<String>,
    #[serde(default, rename = "japanese", deserialize_with = "language")]
    language: Language,
    #[serde(default)]
    moonwalk: SpecialSetting,
    #[serde(default)]
    weapon_reset: SpecialSetting,
}

fn vectors() -> VectorFile {
    toml::from_str::<VectorFile>(&vector_file::read("screens-options").unwrap())
        .expect("the vector file parses")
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

fn options_item(name: &str) -> OptionsItem {
    match name {
        "start-game" => OptionsItem::StartGame,
        "english" => OptionsItem::EnglishText,
        "japanese" => OptionsItem::JapaneseText,
        "controls" => OptionsItem::ControllerSettings,
        "special" => OptionsItem::SpecialSettings,
        other => panic!("unknown options item {other}"),
    }
}

const fn options_item_name(item: OptionsItem) -> &'static str {
    match item {
        OptionsItem::StartGame => "start-game",
        OptionsItem::EnglishText => "english",
        OptionsItem::JapaneseText => "japanese",
        OptionsItem::ControllerSettings => "controls",
        OptionsItem::SpecialSettings => "special",
    }
}

fn special_item(name: &str) -> SpecialItem {
    match name {
        "weapon-reset" => SpecialItem::WeaponReset,
        "moonwalk" => SpecialItem::Moonwalk,
        "end" => SpecialItem::End,
        other => panic!("unknown special item {other}"),
    }
}

const fn special_item_name(item: SpecialItem) -> &'static str {
    match item {
        SpecialItem::WeaponReset => "weapon-reset",
        SpecialItem::Moonwalk => "moonwalk",
        SpecialItem::End => "end",
    }
}

fn dissolve_cursor(name: &str) -> DissolveCursor {
    match name {
        "start-game" => DissolveCursor::StartGame,
        "special" => DissolveCursor::SpecialSettings,
        "controls" => DissolveCursor::ControllerSettings,
        other => panic!("unknown dissolve destination {other}"),
    }
}

const fn dissolve_cursor_name(cursor: DissolveCursor) -> &'static str {
    match cursor {
        DissolveCursor::StartGame => "start-game",
        DissolveCursor::SpecialSettings => "special",
        DissolveCursor::ControllerSettings => "controls",
    }
}

fn file_begins(name: &str) -> FileBegins {
    match name {
        "intro" => FileBegins::Intro,
        "ceres-escape" => FileBegins::Escape,
        "ceres-arrival" => FileBegins::CeresArrival,
        "play" => FileBegins::InPlay,
        other => panic!("unknown file beginning {other}"),
    }
}

const fn file_begins_name(begins: FileBegins) -> &'static str {
    match begins {
        FileBegins::Intro => "intro",
        FileBegins::Escape => "ceres-escape",
        FileBegins::CeresArrival => "ceres-arrival",
        FileBegins::InPlay => "play",
    }
}

fn way_out(name: &str) -> WayOut {
    match name {
        "intro-begins" => WayOut::IntroBegins,
        "escape-begins" => WayOut::EscapeBegins,
        "ceres-begins" => WayOut::CeresBegins,
        "play-continues" => WayOut::PlayContinues,
        "file-select-again" => WayOut::FileSelectAgain,
        "controls-begin" => WayOut::ControlsBegin,
        other => panic!("unknown stage {other}"),
    }
}

const fn way_out_name(way_out: WayOut) -> &'static str {
    match way_out {
        WayOut::IntroBegins => "intro-begins",
        WayOut::EscapeBegins => "escape-begins",
        WayOut::CeresBegins => "ceres-begins",
        WayOut::PlayContinues => "play-continues",
        WayOut::FileSelectAgain => "file-select-again",
        WayOut::ControlsBegin => "controls-begin",
    }
}

fn reported_begins(input: &Input) -> FileBegins {
    let Some(name) = input.begins.as_deref() else {
        return FileBegins::Intro;
    };
    file_begins(name)
}

fn file_start(input: &Input) -> FileStart {
    if input.start == Some(false) {
        return FileStart::NoWay;
    }
    FileStart::Starts(Settings {
        language: input.language,
        weapon_reset: input.weapon_reset,
        moonwalk: input.moonwalk,
    })
}

fn language<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Language, D::Error> {
    Ok(if bool::deserialize(deserializer)? {
        Language::Japanese
    } else {
        Language::English
    })
}

fn optional_language<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Language>, D::Error> {
    language(deserializer).map(Some)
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
            (button, true)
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
        "loading" => OptionsStage::Loading(match before.load_step.unwrap_or(0) {
            0 => LoadStep::First,
            1 => LoadStep::Second,
            other => panic!("unknown load step {other}"),
        }),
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
    let mut after = After {
        screen: Some((light.to_owned(), shown.get())),
        language: Some(settings.language),
        moonwalk: Some(settings.moonwalk),
        weapon_reset: Some(settings.weapon_reset),
        ..After::default()
    };
    let (stage_name, cursor) = match state.stage {
        OptionsStage::Loading(load_step) => {
            after.load_step = Some(match load_step {
                LoadStep::First => 0,
                LoadStep::Second => 1,
            });
            ("loading", None)
        }
        OptionsStage::Brightening(item) => ("brightening", Some(options_item_name(item))),
        OptionsStage::Choosing(item) => ("choosing", Some(options_item_name(item))),
        OptionsStage::Special(item) => ("special", Some(special_item_name(item))),
        OptionsStage::DissolvingOut(dissolving) => {
            after.mosaic = Some(dissolving.blocks.get());
            (
                "dissolving-out",
                Some(dissolve_cursor_name(dissolving.cursor)),
            )
        }
        OptionsStage::DissolvingIn(dissolving) => {
            after.mosaic = Some(dissolving.blocks.get());
            (
                "dissolving-in",
                Some(dissolve_cursor_name(dissolving.cursor)),
            )
        }
        OptionsStage::Leaving { cursor, begins } => {
            after.begins = Some(file_begins_name(begins).to_owned());
            ("leaving", Some(options_item_name(cursor)))
        }
        OptionsStage::Returning(item) => ("returning", Some(options_item_name(item))),
        OptionsStage::HandedOn(way_out) => (way_out_name(way_out), None),
    };
    after.stage = Some(stage_name.to_owned());
    after.cursor = cursor.map(str::to_owned);
    after
}

fn sound_names(sounds: &[MenuSound]) -> Vec<String> {
    sounds
        .iter()
        .map(|sound| {
            match sound {
                MenuSound::CursorMoved => "cursor-moved",
                MenuSound::Selected => "selected",
                MenuSound::MenuOpens => "menu-opens",
                MenuSound::ChoiceMade => "choice-made",
            }
            .to_owned()
        })
        .collect()
}

fn compare_named_field<T: PartialEq + core::fmt::Debug>(
    differences: &mut Vec<String>,
    key: &str,
    expected: Option<&T>,
    actual: Option<&T>,
) {
    if let Some(expected) = expected
        && actual != Some(expected)
    {
        differences.push(format!("{key}: expected {expected:?}, got {actual:?}"));
    }
}

enum Outcome {
    Played(OptionsState, Vec<MenuSound>),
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
            Outcome::Played(state, sounds)
        }
        (None, Some(stage)) => {
            match begin(
                file_select_stage(stage),
                file_start(&vector.input),
                frame_end,
            ) {
                MenuBegins::Begun(begun) => Outcome::Played(begun, Vec::new()),
                MenuBegins::NotYet => Outcome::NotBegun,
                MenuBegins::NoWayToStart => Outcome::Unsupported,
            }
        }
        _ => panic!("{}: either `before` or `file_select`", vector.id),
    }
}

fn differences(vector: &Vector) -> Vec<String> {
    let after = &vector.after;
    let unsupported = after.unsupported;
    let not_begun = after.begun == Some(false);
    let (state, sounds) = match (outcome(vector), unsupported, not_begun) {
        (Outcome::Unsupported, Support::Unsupported, false)
        | (Outcome::NotBegun, Support::Supported, true) => {
            return Vec::new();
        }
        (Outcome::Played(state, sounds), Support::Supported, false) => (state, sounds),
        (Outcome::Played(state, _), ..) => {
            return Vec::from([format!(
                "support {unsupported:?}, begun {}, got the State {state:?}",
                !not_begun
            )]);
        }
        (Outcome::Unsupported | Outcome::NotBegun, ..) => {
            return Vec::from([format!(
                "support {unsupported:?}, begun {}, got neither",
                !not_begun
            )]);
        }
    };
    let mut differences = Vec::new();
    let actual_sounds = sound_names(&sounds);
    if after.requests != actual_sounds {
        differences.push(format!(
            "requests: expected {:?}, got {actual_sounds:?}",
            after.requests
        ));
    }
    compare_state(state, after, &mut differences);
    differences
}

fn compare_state(state: OptionsState, after: &After, d: &mut Vec<String>) {
    let seen = observed(state);
    compare_named_field(d, "stage", after.stage.as_ref(), seen.stage.as_ref());
    compare_named_field(
        d,
        "load_step",
        after.load_step.as_ref(),
        seen.load_step.as_ref(),
    );
    compare_named_field(d, "screen", after.screen.as_ref(), seen.screen.as_ref());
    compare_named_field(d, "cursor", after.cursor.as_ref(), seen.cursor.as_ref());
    compare_named_field(d, "mosaic", after.mosaic.as_ref(), seen.mosaic.as_ref());
    compare_named_field(d, "begins", after.begins.as_ref(), seen.begins.as_ref());
    compare_named_field(
        d,
        "japanese",
        after.language.as_ref(),
        seen.language.as_ref(),
    );
    compare_named_field(
        d,
        "moonwalk",
        after.moonwalk.as_ref(),
        seen.moonwalk.as_ref(),
    );
    compare_named_field(
        d,
        "weapon_reset",
        after.weapon_reset.as_ref(),
        seen.weapon_reset.as_ref(),
    );
}

#[test]
fn the_options_load_work_cuts_report_the_reached_end() {
    let work = vectors().work_cut_vector;
    assert!(!work.is_empty());
    for vector in work {
        let mut state = before_state(&vector.before);
        for cut in vector.cuts {
            let report = match cut.load_work_end {
                LoadOpportunity::EndAdmitted => end_load_work(&mut state),
                LoadOpportunity::Holds => LoadWorkEnd::NoWork,
            };
            assert_eq!(report, cut.report, "{}", vector.id);
            let mut differences = Vec::new();
            compare_state(state, &cut.expect, &mut differences);
            assert!(differences.is_empty(), "{}: {differences:?}", vector.id);
        }
    }
}

#[test]
fn every_vector_passes() {
    let vectors = vectors().vector;
    assert!(!vectors.is_empty(), "the file holds vectors");
    let mut failures = Vec::new();
    for vector in &vectors {
        assert!(
            ["recorded", "constructed"].contains(&vector.source.as_str()),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        failures.extend(
            differences(vector)
                .into_iter()
                .map(|difference| format!("{}: {difference}", vector.id)),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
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
    for (weapon_reset, moonwalk) in [(false, false), (false, true), (true, false), (true, true)] {
        let settings: Settings = toml::from_str(&format!(
            "language = 'English'\nweapon_reset = {weapon_reset}\nmoonwalk = {moonwalk}"
        ))
        .expect("saved player settings");
        assert_eq!(settings.weapon_reset == SpecialSetting::On, weapon_reset);
        assert_eq!(settings.moonwalk == SpecialSetting::On, moonwalk);
        let saved = toml::to_string(&settings).expect("both switches save");
        assert_eq!(
            toml::from_str::<Settings>(&saved).expect("both switches load"),
            settings
        );
    }
}
