#![cfg(test)]

use core::num;

use render::light::{FadeCount, Level, ScreenLight};
use render::{
    Colour, OwnerSets, PALETTE_SLOTS, Palette, ROW_COLOURS, RowColours, SEEN_COLOURS, SeenColours,
    SpriteSet,
};
use scenes::arrival::state::{ArrivalStage, ArrivalState, PauseFrames, StatusBarWait};
use scenes::arrival::{
    ArrivalReport, ArrivalScene, LoadingNews, NewGameStart, Rules, Start, a_new_game_begins,
};
use serde::Deserialize;
use types::{Facing, Pair, Set, StationId};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<String>,
    rules: Option<RulesRow>,
    before: Option<StateRow>,
    begins: Option<BeginsRow>,
    inputs: Option<InputsRow>,
    after: StateRow,
    output: Option<OutputRow>,
    continues: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    rhythm: FadeCount,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum ScreenRow {
    Blanked,
    Shown,
}

impl ScreenRow {
    const fn at(self, level: Level) -> ScreenLight {
        match self {
            Self::Blanked => ScreenLight::Blank(level),
            Self::Shown => ScreenLight::Lit(level),
        }
    }
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum BarRow {
    NotBegun,
    Pausing,
    Up,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct StateRow {
    stage: ArrivalStage,
    level: Level,
    screen: ScreenRow,
    count: FadeCount,
    bar: Option<BarRow>,
    paused: Option<PauseFrames>,
}

impl StateRow {
    fn state(self) -> ArrivalState {
        let status_bar = match self.bar {
            None | Some(BarRow::Up) => StatusBarWait::Up,
            Some(BarRow::NotBegun) => StatusBarWait::NotBegun,
            Some(BarRow::Pausing) => StatusBarWait::Pausing(self.paused.unwrap()),
        };
        assert!(
            self.paused.is_none() || self.bar == Some(BarRow::Pausing),
            "paused is for a Pausing bar only"
        );
        ArrivalState {
            stage: self.stage,
            brightness: self.screen.at(self.level),
            count: self.count,
            status_bar,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeginsRow {
    level: Level,
    screen: ScreenRow,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputsRow {
    start_ready: StartLoading,
    arrival_x: String,
    suit: Option<Vec<String>>,
    colours: Option<GoalColoursRow>,
    pause_begins: Option<bool>,
    own: Option<Vec<String>>,
    start: Option<StartRow>,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
enum StartLoading {
    Pending,
    Ready,
}

impl From<bool> for StartLoading {
    fn from(ready: bool) -> Self {
        if ready { Self::Ready } else { Self::Pending }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRow {
    place: [String; 2],
    view: [String; 2],
    station: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoalColoursRow {
    default: GoalRow,
    at: Vec<IndexedGoal>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GoalRow {
    goal: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexedGoal {
    index: usize,
    goal: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputRow {
    arrives: Option<[String; 2]>,
    pad: Option<[String; 2]>,
    map_shown: Option<bool>,
    play_begins: Option<bool>,
    status_bar_up: Option<bool>,
    others: Option<Others>,
    goal: Option<GoalAfter>,
    goal_at: Option<Vec<IndexedGoal>>,
    now: Option<Vec<IndexedNow>>,
    start: Option<StartOutRow>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartOutRow {
    place: [String; 2],
    prior: [String; 2],
    facing: Facing,
    view: [String; 2],
    remembers: [String; 2],
    station: u16,
    goal: GoalAfter,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Others {
    Goal,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum GoalAfter {
    Kept,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexedNow {
    index: usize,
    now: String,
}

const VECTOR_NUMBER_BASE: u32 = 16;

fn hex(text: &str) -> u16 {
    u16::from_str_radix(text, VECTOR_NUMBER_BASE).unwrap()
}

fn colour(text: &str) -> Colour {
    Colour::new(hex(text)).unwrap()
}

fn place([x, y]: &[String; 2]) -> Pair<num::Wrapping<u16>> {
    Pair {
        x: num::Wrapping(hex(x)),
        y: num::Wrapping(hex(y)),
    }
}

fn row_colours(row: Option<&Vec<String>>) -> RowColours {
    let mut colours = RowColours([Colour::BLACK; ROW_COLOURS]);
    for (slot, text) in colours.0.iter_mut().zip(row.into_iter().flatten()) {
        *slot = colour(text);
    }
    colours
}

fn suit_colours(row: Option<&Vec<String>>) -> SeenColours {
    let mut colours = SeenColours([Colour::BLACK; SEEN_COLOURS]);
    for (slot, text) in colours.0.iter_mut().zip(row.into_iter().flatten()) {
        *slot = colour(text);
    }
    colours
}

const HER_SPRITE_SET: u8 = 4;

fn owner_sets() -> OwnerSets {
    let her = SpriteSet::new(HER_SPRITE_SET).unwrap();
    OwnerSets {
        beam: her,
        suit: her,
        flashing: her,
        common: her,
        actors_by_number: Vec::new(),
    }
}

fn goal(row: Option<&GoalColoursRow>) -> Palette {
    let Some(row) = row else {
        return Palette([Colour::BLACK; PALETTE_SLOTS]);
    };
    let mut goal = Palette([colour(&row.default.goal); PALETTE_SLOTS]);
    for listed in &row.at {
        goal.0[listed.index] = colour(&listed.goal);
    }
    goal
}

fn goal_after(before: &Palette, listed: Option<&Vec<IndexedGoal>>) -> Palette {
    let mut goal = before.clone();
    for listed in listed.into_iter().flatten() {
        goal.0[listed.index] = colour(&listed.goal);
    }
    goal
}

fn start(inputs: Option<&InputsRow>) -> Start {
    let arrival_x = num::Wrapping(inputs.map(|row| hex(&row.arrival_x)).unwrap_or_default());
    let own = || row_colours(inputs.and_then(|row| row.own.as_ref()));
    let Some(given) = inputs.and_then(|row| row.start.as_ref()) else {
        return Start {
            place: Pair {
                x: arrival_x,
                y: num::Wrapping(0),
            },
            view: Pair {
                x: num::Wrapping(0),
                y: num::Wrapping(0),
            },
            station: StationId(0),
            own: own(),
        };
    };
    Start {
        place: place(&given.place),
        view: place(&given.view),
        station: StationId(given.station),
        own: own(),
    }
}

fn news(inputs: Option<&InputsRow>) -> Set<LoadingNews> {
    let mut news = Set::default();
    if let Some(row) = inputs {
        news[LoadingNews::MusicPauseBegins] = row.pause_begins.unwrap_or(false);
        news[LoadingNews::StartReady] = row.start_ready == StartLoading::Ready;
    }
    news
}

fn output_mismatches(
    output: Option<&OutputRow>,
    report: &ArrivalReport,
    goal: &Palette,
) -> Vec<String> {
    let mut wrong = Vec::new();
    let arrives = output.and_then(|o| o.arrives.as_ref()).map(place);
    let pad = output.and_then(|o| o.pad.as_ref()).map(place);
    let map_shown = output.and_then(|o| o.map_shown).unwrap_or(false);
    let play_begins = output.and_then(|o| o.play_begins).unwrap_or(false);
    let status_bar_up = output.and_then(|o| o.status_bar_up).unwrap_or(false);
    let place_now = report.arrival.as_ref().map(|a| a.place);
    if arrives != place_now {
        wrong.push(format!("arrives: expected {arrives:?}, got {place_now:?}"));
    }
    if pad != place_now {
        wrong.push(format!("pad: expected {pad:?}, got {place_now:?}"));
    }
    if map_shown != report.arrival.is_some() {
        wrong.push(format!("map_shown: expected {map_shown}"));
    }
    if play_begins != report.play_begins() {
        wrong.push(format!("play_begins: expected {play_begins}"));
    }
    if status_bar_up != report.status_bar_up.is_some() {
        wrong.push(format!("status_bar_up: expected {status_bar_up}"));
    }
    if let Some(arrival) = report.arrival.as_ref()
        && arrival.facing != Facing::Screen
    {
        wrong.push("facing: expected the screen".to_owned());
    }
    if let Some(row) = output {
        wrong.extend(colour_mismatches(row, report, goal));
    }
    wrong
}

fn colour_mismatches(row: &OutputRow, report: &ArrivalReport, goal: &Palette) -> Vec<String> {
    let Some(now) = &row.now else {
        return Vec::new();
    };
    let Some(arrival) = &report.arrival else {
        return Vec::from(["colours: expected, but she didn't arrive".to_owned()]);
    };
    let mut expected = goal.clone();
    assert!(row.others == Some(Others::Goal), "others must be \"goal\"");
    for listed in now {
        expected.0[listed.index] = colour(&listed.now);
    }
    palette_mismatches("colour", &expected, &arrival.colours)
}

fn palette_mismatches(what: &str, expected: &Palette, got: &Palette) -> Vec<String> {
    (0..PALETTE_SLOTS)
        .filter(|&i| expected.0[i] != got.0[i])
        .map(|i| {
            format!(
                "{what} {i}: expected {:04X}, got {:04X}",
                expected.0[i].bits(),
                got.0[i].bits()
            )
        })
        .collect()
}

fn start_mismatches(row: &StartOutRow, handed: &NewGameStart, goal: &Palette) -> Vec<String> {
    let GoalAfter::Kept = row.goal;
    let expected = NewGameStart {
        place: place(&row.place),
        prior_centre: place(&row.prior),
        facing: row.facing,
        view: place(&row.view),
        remembered: place(&row.remembers),
        station: StationId(row.station),
        goal: goal.clone(),
    };
    if &expected == handed {
        Vec::new()
    } else {
        Vec::from([format!("start: expected {expected:?}, got {handed:?}")])
    }
}

fn run_begins(vector: &Vector, begins: &BeginsRow) -> Vec<String> {
    let inputs = vector.inputs.as_ref();
    let handed_goal = goal(inputs.and_then(|row| row.colours.as_ref()));
    let brightness = begins.screen.at(begins.level);
    let (state, handed) = a_new_game_begins(brightness, handed_goal.clone(), &start(inputs));
    let mut wrong = Vec::new();
    let expected = vector.after.state();
    if state != expected {
        wrong.push(format!("after: expected {expected:?}, got {state:?}"));
    }
    let output = vector.output.as_ref().unwrap();
    let expected_goal = goal_after(&handed_goal, output.goal_at.as_ref());
    wrong.extend(start_mismatches(
        output.start.as_ref().unwrap(),
        &handed,
        &expected_goal,
    ));
    assert!(
        output.arrives.is_none() && output.status_bar_up.is_none() && output.now.is_none(),
        "the new game's beginning reports only its start"
    );
    wrong
}

fn run_frame(vector: &Vector, mut state: ArrivalState) -> Vec<String> {
    let mut rules = Rules::REFERENCE;
    if let Some(row) = vector.rules.as_ref() {
        rules.rhythm = row.rhythm;
    }
    let inputs = vector.inputs.as_ref();
    let suit = suit_colours(inputs.and_then(|row| row.suit.as_ref()));
    let goal_before = goal(inputs.and_then(|row| row.colours.as_ref()));
    let report = ArrivalScene {
        start: &start(inputs),
        suit: &suit,
        sets: &owner_sets(),
        rules,
    }
    .step(&mut state, news(inputs), &goal_before);
    let mut wrong = Vec::new();
    let expected = vector.after.state();
    if state != expected {
        wrong.push(format!("after: expected {expected:?}, got {state:?}"));
    }
    if report.brightness != expected.brightness {
        wrong.push(format!("brightness: got {:?}", report.brightness));
    }
    let output = vector.output.as_ref();
    if let Some(o) = output {
        assert!(o.start.is_none(), "start is for begins only");
        assert!(
            !matches!(o.goal, Some(GoalAfter::Kept)) || o.goal_at.is_none(),
            "a goal kept lists no goal colour"
        );
    }
    let expected_goal = goal_after(&goal_before, output.and_then(|o| o.goal_at.as_ref()));
    let goal_now = goal_now(&report, &goal_before);
    wrong.extend(palette_mismatches("goal", &expected_goal, goal_now));
    wrong.extend(output_mismatches(output, &report, goal_now));
    wrong
}

fn goal_now<'a>(report: &'a ArrivalReport, goal_before: &'a Palette) -> &'a Palette {
    let Some(up) = report.status_bar_up.as_ref() else {
        return goal_before;
    };
    &up.goal
}

fn run(vector: &Vector) -> Vec<String> {
    match (&vector.begins, vector.before) {
        (Some(begins), None) => run_begins(vector, begins),
        (None, Some(before)) => run_frame(vector, restored(before.state())),
        _ => Vec::from(["a vector has either before or begins".to_owned()]),
    }
}

const FADE_ENDPOINT_VECTORS: &str = r#"
[[vector]]
id = "C-longest-hold"
source = "constructed"
entries = ["PictureBrightens"]
before = { stage = "FadingIn", level = 0, screen = "Blanked", count = 32768 }
after = { stage = "FadingIn", level = 0, screen = "Blanked", count = 32767 }

[[vector]]
id = "C-longest-reload"
source = "constructed"
entries = ["PictureBrightens"]
rules = { rhythm = 32768 }
before = { stage = "FadingIn", level = 0, screen = "Blanked", count = 0 }
after = { stage = "FadingIn", level = 1, screen = "Shown", count = 32768 }

[[vector]]
id = "C-zero-rhythm"
source = "constructed"
entries = ["PictureBrightens"]
rules = { rhythm = 0 }
before = { stage = "FadingIn", level = 1, screen = "Shown", count = 0 }
after = { stage = "FadingIn", level = 2, screen = "Shown", count = 0 }
"#;

// The `ASavedArrivalBegins` vectors run from the Options report through flow's envelope, so
// flow's `screens_arrival_saved_vectors` test runs them; this one checks they cite only that entry.
const SAVED_ENTRY: &str = "ASavedArrivalBegins";
const SAVED_REPORT_KEY: &str = "report";

fn is_saved_entry(table: &toml::Table) -> bool {
    table.contains_key(SAVED_REPORT_KEY)
}

fn read_vectors(text: &str) -> Vec<Vector> {
    let tables = toml::from_str::<VectorFile>(text).unwrap().vector;
    assert_ne!(tables.len(), 0);
    let headers = text
        .lines()
        .filter(|line| line.starts_with("[[vector]]"))
        .count();
    assert_eq!(tables.len(), headers);
    tables
        .into_iter()
        .filter(|table| !is_saved_entry(table))
        .map(|table| toml::Value::Table(table).try_into().unwrap())
        .collect()
}

#[test]
fn the_saved_entry_vectors_cite_only_the_saved_entry() {
    let text = vector_file::read("screens-arrival").unwrap();
    let saved: Vec<toml::Table> = toml::from_str::<VectorFile>(&text)
        .unwrap()
        .vector
        .into_iter()
        .filter(is_saved_entry)
        .collect();
    assert_ne!(saved.len(), 0);
    for table in saved {
        let entries = table["entries"].as_array().unwrap();
        assert_eq!(
            entries,
            &[toml::Value::from(SAVED_ENTRY)],
            "{}",
            table["id"]
        );
    }
}

fn vectors() -> Vec<Vector> {
    let mut vectors = read_vectors(&vector_file::read("screens-arrival").unwrap());
    vectors.extend(read_vectors(FADE_ENDPOINT_VECTORS));
    vectors
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    let failures: Vec<String> = vectors
        .iter()
        .flat_map(|v| {
            run(v)
                .into_iter()
                .map(move |line| format!("{}: {line}", v.id))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_continued_vector_starts_where_its_previous_frame_ended() {
    let vectors = vectors();
    for vector in &vectors {
        let Some(previous) = &vector.continues else {
            continue;
        };
        let previous = vectors.iter().find(|v| &v.id == previous).unwrap();
        assert_eq!(
            previous.after.state(),
            vector.before.unwrap().state(),
            "{}",
            vector.id
        );
    }
}

#[test]
fn every_vector_has_a_source_and_an_entry() {
    for vector in vectors() {
        assert!(!vector.entries.is_empty(), "{}", vector.id);
        assert!(matches!(
            vector.source,
            Source::Recorded | Source::Constructed
        ));
    }
}

fn restored(state: ArrivalState) -> ArrivalState {
    let saved = toml::to_string(&state).unwrap();
    let loaded = toml::from_str::<ArrivalState>(&saved).unwrap();
    assert_eq!(loaded, state);
    loaded
}

#[test]
fn the_state_saves_and_restores_as_it_is() {
    for vector in vectors() {
        restored(vector.after.state());
    }
}

const LONGEST_FADE: u16 = 32_768;
const AFTER_LONGEST_FADE: u16 = LONGEST_FADE + 1;
const LAST_PAUSE_FRAME: u8 = 20;
const AFTER_LAST_PAUSE_FRAME: u8 = LAST_PAUSE_FRAME + 1;

#[derive(Deserialize)]
struct Loaded<T> {
    value: T,
}

#[test]
fn fade_count_and_rhythm_load_only_within_the_fade_range() {
    for endpoint in [0, LONGEST_FADE] {
        let count = FadeCount::new(endpoint).unwrap();
        let loaded: Loaded<FadeCount> = toml::from_str(&format!("value = {endpoint}")).unwrap();
        assert_eq!(count.get(), endpoint);
        assert_eq!(loaded.value, count);
        let rule: RulesRow = toml::from_str(&format!("rhythm = {endpoint}")).unwrap();
        assert_eq!(rule.rhythm, count);
    }
    assert_eq!(FadeCount::new(AFTER_LONGEST_FADE), None);
    for outside in [-1, i64::from(AFTER_LONGEST_FADE)] {
        assert!(toml::from_str::<Loaded<FadeCount>>(&format!("value = {outside}")).is_err());
        assert!(toml::from_str::<RulesRow>(&format!("rhythm = {outside}")).is_err());
    }
}

#[test]
fn pause_frames_construct_and_load_only_from_one_to_twenty() {
    for endpoint in [1, LAST_PAUSE_FRAME] {
        let frames = PauseFrames::new(endpoint).unwrap();
        let loaded: Loaded<PauseFrames> = toml::from_str(&format!("value = {endpoint}")).unwrap();
        assert_eq!(frames.get(), endpoint);
        assert_eq!(loaded.value, frames);
    }
    assert_eq!(PauseFrames::new(LAST_PAUSE_FRAME).unwrap().one_more(), None);
    for outside in [0, AFTER_LAST_PAUSE_FRAME] {
        assert_eq!(PauseFrames::new(outside), None);
        assert!(toml::from_str::<Loaded<PauseFrames>>(&format!("value = {outside}")).is_err());
    }
}
