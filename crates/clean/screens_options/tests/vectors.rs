//! Runs every vector of the options menu's file through the model, and checks the catalogue
//! against the spec's entries.
#![cfg(test)]

use enum_map::EnumMap;
use screens_options::{
    BehaviourId, Button, FileStart, FrameEnd, MenuBegins, MenuSound, Pressed, begin, behaviour,
    step,
};
use serde::Deserialize;
use toml::{Table, Value};
use types::Checked;
use types::file_select::{
    self, CopyAndClear, FadeWait, FileSelectStage, MenuItem, MenuPhase, MenuState, Slot,
};
use types::options::{
    BlockSize, DissolveCursor, Dissolving, FileBegins, Language, LoadStep, OptionsItem,
    OptionsStage, OptionsState, Settings, SpecialItem, WayOut,
};
use types::power_on::{Level, ScreenLight};

/// The keys `after` may check, besides `requests`, `unsupported` and `begun`.
const STATE_KEYS: [&str; 9] = [
    "stage",
    "load_step",
    "screen",
    "cursor",
    "mosaic",
    "begins",
    "japanese",
    "moonwalk",
    "weapon_reset",
];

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
    before: Option<Before>,
    file_select: Option<String>,
    finished: u8,
    #[serde(default)]
    pressed: Vec<Vec<String>>,
    #[serde(default)]
    input: Input,
    after: Table,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Input {
    begins: Option<String>,
    start: Option<bool>,
    #[serde(default)]
    japanese: bool,
    #[serde(default)]
    moonwalk: bool,
    #[serde(default)]
    weapon_reset: bool,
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
    japanese: bool,
    moonwalk: bool,
    weapon_reset: bool,
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-options").unwrap())
        .expect("the vector file parses")
        .vector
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

/// Save memory's report of how the chosen file begins: a new file when absent.
fn reported_begins(input: &Input) -> FileBegins {
    input
        .begins
        .as_deref()
        .map_or(FileBegins::Intro, file_begins)
}

/// Save memory's start for the chosen file as the menu begins.
fn file_start(input: &Input) -> FileStart {
    if input.start == Some(false) {
        return FileStart::NoWay;
    }
    FileStart::Starts(Settings {
        language: language(input.japanese),
        weapon_reset: input.weapon_reset,
        moonwalk: input.moonwalk,
    })
}

const fn language(japanese: bool) -> Language {
    if japanese {
        Language::Japanese
    } else {
        Language::English
    }
}

/// File select's stage by its name; the menu's other fields are any it may hold.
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
        fade_wait: FadeWait(0),
    })
}

fn button(name: &str) -> Button {
    match name {
        "A" => Button::A,
        "B" => Button::B,
        "X" => Button::X,
        "Y" => Button::Y,
        "L" => Button::L,
        "R" => Button::R,
        "Start" => Button::Start,
        "Select" => Button::Select,
        "Up" => Button::Up,
        "Down" => Button::Down,
        "Left" => Button::Left,
        "Right" => Button::Right,
        other => panic!("unknown button {other}"),
    }
}

fn frame_end(vector: &Vector) -> FrameEnd {
    let finished = usize::from(vector.finished);
    assert!(finished <= 1, "{}: one frame end at a time", vector.id);
    assert!(
        vector.pressed.len() <= finished,
        "{}: a list of buttons for each finished frame",
        vector.id
    );
    if finished == 0 {
        return FrameEnd::Busy;
    }
    let mut pressed = Pressed::default();
    for name in vector.pressed.iter().flatten() {
        pressed[button(name)] = true;
    }
    FrameEnd::Finished(pressed)
}

fn before_state(before: &Before) -> OptionsState {
    OptionsState {
        stage: before_stage(before),
        screen: screen(&before.screen),
        settings: Settings {
            language: language(before.japanese),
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

fn text(value: &str) -> Value {
    Value::String(value.to_owned())
}

fn number(value: u8) -> Value {
    Value::Integer(i64::from(value))
}

/// The State as the vector file writes it.
fn observed(state: OptionsState) -> Table {
    let mut table = Table::new();
    let (light, shown) = match state.screen {
        ScreenLight::Blank(level) => ("blank", level),
        ScreenLight::Lit(level) => ("lit", level),
    };
    table.insert(
        "screen".into(),
        Value::Array(vec![text(light), number(shown.get())]),
    );
    let settings = state.settings;
    table.insert(
        "japanese".into(),
        Value::Boolean(settings.language == Language::Japanese),
    );
    table.insert("moonwalk".into(), Value::Boolean(settings.moonwalk));
    table.insert("weapon_reset".into(), Value::Boolean(settings.weapon_reset));
    let (stage_name, cursor) = match state.stage {
        OptionsStage::Loading(load_step) => {
            let step = match load_step {
                LoadStep::First => 0,
                LoadStep::Second => 1,
            };
            table.insert("load_step".into(), number(step));
            ("loading", None)
        }
        OptionsStage::Brightening(item) => ("brightening", Some(options_item_name(item))),
        OptionsStage::Choosing(item) => ("choosing", Some(options_item_name(item))),
        OptionsStage::Special(item) => ("special", Some(special_item_name(item))),
        OptionsStage::DissolvingOut(dissolving) => {
            table.insert("mosaic".into(), number(dissolving.blocks.get()));
            (
                "dissolving-out",
                Some(dissolve_cursor_name(dissolving.cursor)),
            )
        }
        OptionsStage::DissolvingIn(dissolving) => {
            table.insert("mosaic".into(), number(dissolving.blocks.get()));
            (
                "dissolving-in",
                Some(dissolve_cursor_name(dissolving.cursor)),
            )
        }
        OptionsStage::Leaving { cursor, begins } => {
            table.insert("begins".into(), text(file_begins_name(begins)));
            ("leaving", Some(options_item_name(cursor)))
        }
        OptionsStage::Returning(item) => ("returning", Some(options_item_name(item))),
        OptionsStage::HandedOn(way_out) => (way_out_name(way_out), None),
    };
    table.insert("stage".into(), text(stage_name));
    if let Some(cursor) = cursor {
        table.insert("cursor".into(), text(cursor));
    }
    table
}

fn sound_names(sounds: &[MenuSound]) -> Value {
    Value::Array(
        sounds
            .iter()
            .map(|sound| {
                text(match sound {
                    MenuSound::CursorMoved => "cursor-moved",
                    MenuSound::Selected => "selected",
                })
            })
            .collect(),
    )
}

/// What the frame end did, as the vector's `after` reads it.
enum Outcome {
    /// The menu played it: the State after it and the sounds asked for.
    Played(OptionsState, Vec<MenuSound>),
    /// The run refuses it as Unsupported.
    Unsupported,
    /// The menu did not begin.
    NotBegun,
}

fn outcome(vector: &Vector) -> Outcome {
    let frame_end = frame_end(vector);
    match (&vector.before, &vector.file_select) {
        (Some(before), None) => {
            let mut state = before_state(before);
            step(&mut state, frame_end, reported_begins(&vector.input))
                .map_or(Outcome::Unsupported, |sounds| {
                    Outcome::Played(state, sounds)
                })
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

/// What differs between the vector's `after` and the model's, one line each.
fn differences(vector: &Vector) -> Vec<String> {
    let unsupported = vector.after.get("unsupported") == Some(&Value::Boolean(true));
    let not_begun = vector.after.get("begun") == Some(&Value::Boolean(false));
    let (state, sounds) = match (outcome(vector), unsupported, not_begun) {
        (Outcome::Unsupported, true, false) | (Outcome::NotBegun, false, true) => {
            return Vec::new();
        }
        (Outcome::Played(state, sounds), false, false) => (state, sounds),
        (Outcome::Played(state, _), ..) => {
            return vec![format!(
                "unsupported {unsupported}, begun {}, got the State {state:?}",
                !not_begun
            )];
        }
        (Outcome::Unsupported | Outcome::NotBegun, ..) => {
            return vec![format!(
                "unsupported {unsupported}, begun {}, got neither",
                !not_begun
            )];
        }
    };
    let observed = observed(state);
    let mut differences = Vec::new();
    let expected_sounds = vector
        .after
        .get("requests")
        .cloned()
        .unwrap_or_else(|| Value::Array(Vec::new()));
    let actual_sounds = sound_names(&sounds);
    if expected_sounds != actual_sounds {
        differences.push(format!(
            "requests: expected {expected_sounds}, got {actual_sounds}"
        ));
    }
    for (key, expected) in &vector.after {
        if key == "requests" {
            continue;
        }
        assert!(
            STATE_KEYS.contains(&key.as_str()),
            "{}: unknown key {key}",
            vector.id
        );
        let actual = observed.get(key);
        if actual != Some(expected) {
            differences.push(format!("{key}: expected {expected}, got {actual:?}"));
        }
    }
    differences
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty(), "the file holds vectors");
    let mut failures = Vec::new();
    for vector in &vectors {
        assert!(
            ["recorded", "constructed"].contains(&vector.source.as_str()),
            "{}: unknown source {}",
            vector.id,
            vector.source
        );
        for difference in differences(vector) {
            failures.push(format!("{}: {difference}", vector.id));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

fn every_id() -> Vec<BehaviourId> {
    EnumMap::<BehaviourId, ()>::default()
        .into_iter()
        .map(|(id, ())| id)
        .collect()
}

fn id_named(name: &str) -> BehaviourId {
    every_id()
        .into_iter()
        .find(|id| format!("{id:?}") == name)
        .unwrap_or_else(|| panic!("no catalogue entry {name}"))
}

#[test]
fn every_vector_entry_is_in_the_catalogue() {
    for vector in vectors() {
        assert!(
            !vector.entries.is_empty(),
            "{}: names its entries",
            vector.id
        );
        for entry in &vector.entries {
            id_named(entry);
        }
    }
}

#[test]
fn every_entry_checked_by_vectors_has_one() {
    let vectors = vectors();
    for id in every_id() {
        let entry = behaviour(id);
        assert_eq!(entry.id, id, "the catalogue's row for {id:?} names it");
        let exercised = vectors
            .iter()
            .flat_map(|vector| &vector.entries)
            .any(|name| id_named(name) == id);
        assert_eq!(
            exercised,
            entry.checked == Checked::ByVectors,
            "{id:?}: checked by vectors exactly when a vector exercises it"
        );
    }
}
