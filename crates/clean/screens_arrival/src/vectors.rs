//! Runs every vector of `scenarios/vectors/screens-arrival.toml` through the model. The file's
//! header gives its format; any key it doesn't name fails the read.

use core::num::Wrapping;

use crate::catalogue::{BehaviourId, catalogue};
use crate::{
    LoadingNews, NewGameStart, Report, Rules, Start, SuitColours, a_new_game_begins, step,
};
use serde::Deserialize;
use types::arrival::{ArrivalStage, ArrivalState, FadeFrames, PauseFrames, StatusBarWait};
use types::brightness::{Blanking, Brightness, Level};
use types::{
    Checked, Colour, Facing, PALETTE_SLOTS, Pair, Palette, ROW_COLOURS, RowColours, Set, StationId,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: Source,
    entries: Vec<BehaviourName>,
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

/// A behaviour's name as the vectors write it: each the name of a `BehaviourId`.
#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum BehaviourName {
    ANewGameBegins,
    StartsInTheDark,
    TheStatusBarGoesUp,
    ArrivesAtTheTop,
    PictureBrightens,
    PlayBegins,
}

impl BehaviourName {
    const fn id(self) -> BehaviourId {
        match self {
            Self::ANewGameBegins => BehaviourId::ANewGameBegins,
            Self::StartsInTheDark => BehaviourId::StartsInTheDark,
            Self::TheStatusBarGoesUp => BehaviourId::TheStatusBarGoesUp,
            Self::ArrivesAtTheTop => BehaviourId::ArrivesAtTheTop,
            Self::PictureBrightens => BehaviourId::PictureBrightens,
            Self::PlayBegins => BehaviourId::PlayBegins,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RulesRow {
    rhythm: FadeFrames,
}

/// The status bar's wait as the vectors write it; its frames are in `paused`.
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
    screen: Blanking,
    count: FadeFrames,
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
            brightness: Brightness {
                level: self.level,
                blanking: self.screen,
            },
            count: self.count,
            status_bar,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeginsRow {
    level: Level,
    screen: Blanking,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputsRow {
    start_ready: bool,
    arrival_x: String,
    suit: Option<Vec<String>>,
    colours: Option<GoalColoursRow>,
    pause_begins: Option<bool>,
    own: Option<Vec<String>>,
    start: Option<StartRow>,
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

/// The base the vector file writes its numbers in: hexadecimal.
const VECTOR_NUMBER_BASE: u32 = 16;

/// A number as the vector file writes it, in hexadecimal.
fn hex(text: &str) -> u16 {
    u16::from_str_radix(text, VECTOR_NUMBER_BASE).unwrap()
}

fn colour(text: &str) -> Colour {
    Colour::new(hex(text)).unwrap()
}

fn place([x, y]: &[String; 2]) -> Pair<Wrapping<u16>> {
    Pair {
        x: Wrapping(hex(x)),
        y: Wrapping(hex(y)),
    }
}

/// Sixteen colours in order. Black stands in for any colour a vector doesn't give: such a
/// vector checks no colour.
fn row_colours(row: Option<&Vec<String>>) -> RowColours {
    let mut colours = RowColours([Colour::BLACK; ROW_COLOURS]);
    for (slot, text) in colours.0.iter_mut().zip(row.into_iter().flatten()) {
        *slot = colour(text);
    }
    colours
}

/// The goal colours a vector gives, all black where it gives none.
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

/// The goal colours a vector expects after its frame: those before, with the listed ones.
fn goal_after(before: &Palette, listed: Option<&Vec<IndexedGoal>>) -> Palette {
    let mut goal = before.clone();
    for listed in listed.into_iter().flatten() {
        goal.0[listed.index] = colour(&listed.goal);
    }
    goal
}

/// The start the vector gives. Where it gives no start, her place is `arrival_x` at the top
/// and the view and station stand-ins: such a vector reads only her x and the own colours.
fn start(inputs: Option<&InputsRow>) -> Start {
    let arrival_x = inputs.map_or(Wrapping(0), |row| Wrapping(hex(&row.arrival_x)));
    let given = inputs.and_then(|row| row.start.as_ref());
    Start {
        place: given.map_or(
            Pair {
                x: arrival_x,
                y: Wrapping(0),
            },
            |row| place(&row.place),
        ),
        view: given.map_or(
            Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            |row| place(&row.view),
        ),
        station: StationId(given.map_or(0, |row| row.station)),
        own: row_colours(inputs.and_then(|row| row.own.as_ref())),
    }
}

/// What the start's loading reports this frame, by the vector.
fn news(inputs: Option<&InputsRow>) -> Set<LoadingNews> {
    let mut news = Set::default();
    if let Some(row) = inputs {
        news[LoadingNews::MusicPauseBegins] = row.pause_begins.unwrap_or(false);
        news[LoadingNews::StartReady] = row.start_ready;
    }
    news
}

/// What differs between the vector's output and the report, one line each.
fn output_mismatches(output: Option<&OutputRow>, report: &Report, goal: &Palette) -> Vec<String> {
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
    if play_begins != report.play_begins {
        wrong.push(format!("play_begins: expected {play_begins}"));
    }
    if status_bar_up != report.status_bar_up.is_some() {
        wrong.push(format!("status_bar_up: expected {status_bar_up}"));
    }
    if report
        .arrival
        .as_ref()
        .is_some_and(|a| a.facing != Facing::Screen)
    {
        wrong.push("facing: expected the screen".to_owned());
    }
    if let Some(row) = output {
        wrong.extend(colour_mismatches(row, report, goal));
    }
    wrong
}

/// The screen's colours the vector lists, then every other one against its goal.
fn colour_mismatches(row: &OutputRow, report: &Report, goal: &Palette) -> Vec<String> {
    let Some(now) = &row.now else {
        return Vec::new();
    };
    let Some(arrival) = &report.arrival else {
        return vec!["colours: expected, but she didn't arrive".to_owned()];
    };
    let mut expected = goal.clone();
    assert!(row.others == Some(Others::Goal), "others must be \"goal\"");
    for listed in now {
        expected.0[listed.index] = colour(&listed.now);
    }
    palette_mismatches("colour", &expected, &arrival.colours)
}

/// Each colour that differs between two palettes, one line each.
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

/// What differs between the new game's start the vector expects and the one handed on.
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
        vec![format!("start: expected {expected:?}, got {handed:?}")]
    }
}

/// Runs a vector in which the new game begins; what it gets wrong, one line each.
fn run_begins(vector: &Vector, begins: &BeginsRow) -> Vec<String> {
    let inputs = vector.inputs.as_ref();
    let handed_goal = goal(inputs.and_then(|row| row.colours.as_ref()));
    let brightness = Brightness {
        level: begins.level,
        blanking: begins.screen,
    };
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

/// Runs a vector of one frame from a State; what it gets wrong, one line each.
fn run_frame(vector: &Vector, before: StateRow) -> Vec<String> {
    let rules = vector
        .rules
        .as_ref()
        .map_or(Rules::REFERENCE, |row| Rules { rhythm: row.rhythm });
    let inputs = vector.inputs.as_ref();
    let suit = SuitColours(row_colours(inputs.and_then(|row| row.suit.as_ref())));
    let goal_before = goal(inputs.and_then(|row| row.colours.as_ref()));
    let mut state = before.state();
    let report = step(
        &mut state,
        news(inputs),
        &start(inputs),
        &suit,
        &goal_before,
        rules,
    );
    let mut wrong = Vec::new();
    let expected = vector.after.state();
    if state != expected {
        wrong.push(format!("after: expected {expected:?}, got {state:?}"));
    }
    if report.brightness != expected.brightness {
        wrong.push(format!("brightness: got {:?}", report.brightness));
    }
    let output = vector.output.as_ref();
    assert!(
        output.is_none_or(|o| o.start.is_none()),
        "start is for begins only"
    );
    assert!(
        output.is_none_or(|o| !matches!(o.goal, Some(GoalAfter::Kept)) || o.goal_at.is_none()),
        "a goal kept lists no goal colour"
    );
    let expected_goal = goal_after(&goal_before, output.and_then(|o| o.goal_at.as_ref()));
    let goal_now = report
        .status_bar_up
        .as_ref()
        .map_or(&goal_before, |up| &up.goal);
    wrong.extend(palette_mismatches("goal", &expected_goal, goal_now));
    wrong.extend(output_mismatches(output, &report, goal_now));
    wrong
}

/// Runs one vector; what it gets wrong, one line each.
fn run(vector: &Vector) -> Vec<String> {
    match (&vector.begins, vector.before) {
        (Some(begins), None) => run_begins(vector, begins),
        (None, Some(before)) => run_frame(vector, before),
        _ => vec!["a vector has either before or begins".to_owned()],
    }
}

fn vectors() -> Vec<Vector> {
    toml::from_str::<VectorFile>(&vector_file::read("screens-arrival").unwrap())
        .unwrap()
        .vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let tables = vector_file::read("screens-arrival")
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("[[vector]]"))
        .count();
    assert_eq!(vectors.len(), tables);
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

#[test]
fn every_behaviour_checked_by_vectors_has_one() {
    let vectors = vectors();
    for (id, behaviour) in catalogue() {
        assert_eq!(behaviour.id, id);
        if behaviour.checked == Checked::ByVectors {
            let exercised = vectors
                .iter()
                .any(|v| v.entries.iter().any(|name| name.id() == id));
            assert!(exercised, "{id:?} has no vector");
        }
    }
}

#[test]
fn the_state_saves_and_restores_as_it_is() {
    for vector in vectors() {
        let state = vector.after.state();
        let saved = toml::to_string(&state).unwrap();
        assert_eq!(toml::from_str::<ArrivalState>(&saved).unwrap(), state);
    }
}
