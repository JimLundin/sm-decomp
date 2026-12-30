#![cfg(test)]

mod light_vectors;
mod saved_arrival;

use core::num;

use light_vectors::{RulesRow, ScreenRow};
use render::light::{FadeCount, Level};
use render::{Colour, OwnerSets, Palette, RowColours, SeenColours, SpriteSet};
use scenes::arrival::state::{ArrivalStage, ArrivalState, PauseFrames, StatusBarWait};
use scenes::arrival::{
    ArrivalReport, ArrivalScene, LoadingNews, NewGameBegun, NewGameStart, Rules, Start,
    new_game_begins,
};
use serde::Deserialize;
use types::{Facing, Pair, Px, Set, StationId};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: vector_file::NonEmpty<Vector>,
    saved_vector: vector_file::NonEmpty<saved_arrival::SavedVector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: VectorName,
    #[serde(rename = "source")]
    _source: Source,
    #[serde(rename = "entries")]
    _entries: vector_file::NonEmpty<String>,
    rules: Option<RulesRow>,
    before: Option<StateRow>,
    begins: Option<BeginsRow>,
    inputs: Option<InputsRow>,
    after: StateRow,
    output: Option<OutputRow>,
    continues: Option<VectorName>,
}

#[derive(Deserialize, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct VectorName(String);

impl VectorName {
    fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Recorded,
    Constructed,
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
        let stray_pause = match self.bar {
            Some(BarRow::Pausing) => None,
            None | Some(BarRow::Up | BarRow::NotBegun) => self.paused,
        };
        assert_eq!(stray_pause, None, "paused is for a Pausing bar only");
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
    start_loading: StartLoading,
    arrival_x: Px,
    suit: Option<SeenColours>,
    colours: Option<GoalColoursRow>,
    music_pause: Option<MusicPause>,
    own: Option<RowColours>,
    start: Option<StartRow>,
}

#[derive(Deserialize)]
enum MusicPause {
    Starts,
    Unchanged,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum PlayArrival {
    Waiting,
    Begins,
}

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum BarArrival {
    Unchanged,
    Raised,
}

#[derive(Deserialize, PartialEq, Eq)]
enum StartLoading {
    Pending,
    Ready,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StartRow {
    place: Pair<Px>,
    view: Pair<Px>,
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
    goal: Colour,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexedGoal {
    index: usize,
    goal: Colour,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OutputRow {
    arrives: Option<Pair<Px>>,
    pad: Option<Pair<Px>>,
    play: Option<PlayArrival>,
    status_bar: Option<BarArrival>,
    others: Option<Others>,
    goal: Option<GoalAfter>,
    goal_at: Option<Vec<IndexedGoal>>,
    now: Option<Vec<IndexedNow>>,
    start: Option<StartOutRow>,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct StartOutRow {
    place: Pair<Px>,
    prior: Pair<Px>,
    facing: Facing,
    view: Pair<Px>,
    remembers: Pair<Px>,
    station: u16,
    goal: GoalAfter,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Others {
    Goal,
}

#[derive(Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum GoalAfter {
    Kept,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexedNow {
    index: usize,
    now: Colour,
}

const SAMUS_SPRITE_SET: u8 = 4;

fn owner_sets() -> OwnerSets {
    let samus = SpriteSet::new(SAMUS_SPRITE_SET).unwrap();
    OwnerSets {
        beam: samus,
        suit: samus,
        flashing: samus,
        common: samus,
        actors_by_number: Vec::new(),
    }
}

fn goal(row: Option<&GoalColoursRow>) -> Palette {
    let Some(entry) = row else {
        return Palette::BLACK;
    };
    Palette(core::array::from_fn(|slot| {
        match last_goal(&entry.at, slot) {
            Some(goal) => goal,
            None => entry.default.goal,
        }
    }))
}

fn last_goal(listed: &[IndexedGoal], slot: usize) -> Option<Colour> {
    listed
        .iter()
        .rev()
        .find(|item| item.index == slot)
        .map(|item| item.goal)
}

fn goal_after(Palette(before): &Palette, listed: Option<&Vec<IndexedGoal>>) -> Palette {
    let goals = match listed {
        Some(goals) => goals.as_slice(),
        None => &[],
    };
    Palette(core::array::from_fn(|slot| match last_goal(goals, slot) {
        Some(goal) => goal,
        None => before.get(slot).copied().expect("a palette slot"),
    }))
}

fn start(inputs: Option<&InputsRow>) -> Start {
    let arrival_x = inputs.map(|row| row.arrival_x).unwrap_or_default();
    let own = || inputs.and_then(|row| row.own).unwrap_or(RowColours::BLACK);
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
        place: given.place,
        view: given.view,
        station: StationId(given.station),
        own: own(),
    }
}

fn news(inputs: Option<&InputsRow>) -> Set<LoadingNews> {
    let mut news = Set::default();
    if let Some(row) = inputs {
        if matches!(row.music_pause, Some(MusicPause::Starts)) {
            news.insert(LoadingNews::MusicPauseBegins);
        } else {
            news.remove(LoadingNews::MusicPauseBegins);
        }
        if row.start_loading == StartLoading::Ready {
            news.insert(LoadingNews::StartReady);
        } else {
            news.remove(LoadingNews::StartReady);
        }
    }
    news
}

fn output_mismatches(
    output: Option<&OutputRow>,
    report: &ArrivalReport,
    goal: &Palette,
) -> Vec<String> {
    let play = output.and_then(|o| o.play).unwrap_or(PlayArrival::Waiting);
    let bar = output
        .and_then(|o| o.status_bar)
        .unwrap_or(BarArrival::Unchanged);
    let play_wrong = if (play == PlayArrival::Begins) == report.is_play_beginning() {
        None
    } else {
        Some(format!("play: expected {play:?}"))
    };
    let bar_wrong = if (bar == BarArrival::Raised) == report.status_bar_up.is_some() {
        None
    } else {
        Some(format!("status_bar: expected {bar:?}"))
    };
    let facing_wrong = report
        .arrival
        .as_ref()
        .filter(|arrival| arrival.facing != Facing::Screen)
        .map(|_| "facing: expected the screen".to_owned());
    let colours_wrong = output
        .map(|row| colour_mismatches(row, report, goal))
        .unwrap_or_default();
    place_mismatches(output, report)
        .into_iter()
        .chain([play_wrong, bar_wrong, facing_wrong])
        .flatten()
        .chain(colours_wrong)
        .collect()
}

fn place_mismatches(output: Option<&OutputRow>, report: &ArrivalReport) -> [Option<String>; 2] {
    let arrives = output.and_then(|o| o.arrives);
    let pad = output.and_then(|o| o.pad);
    let place_now = report.arrival.as_ref().map(|a| a.place);
    let arrives_wrong = if arrives == place_now {
        None
    } else {
        Some(format!("arrives: expected {arrives:?}, got {place_now:?}"))
    };
    let pad_wrong = if pad == place_now {
        None
    } else {
        Some(format!("pad: expected {pad:?}, got {place_now:?}"))
    };
    [arrives_wrong, pad_wrong]
}

fn colour_mismatches(
    row: &OutputRow,
    report: &ArrivalReport,
    Palette(goal): &Palette,
) -> Vec<String> {
    let Some(now) = &row.now else {
        return Vec::new();
    };
    let Some(arrival) = &report.arrival else {
        return Vec::from(["colours: expected, but she didn't arrive".to_owned()]);
    };
    assert_eq!(row.others, Some(Others::Goal), "others must be \"goal\"");
    let expected = Palette(core::array::from_fn(|slot| {
        match now.iter().rev().find(|listed| listed.index == slot) {
            Some(listed) => listed.now,
            None => goal.get(slot).copied().expect("a palette slot"),
        }
    }));
    palette_mismatches("colour", &expected, &arrival.colours)
}

fn palette_mismatches(
    what: &str,
    Palette(expected): &Palette,
    Palette(got): &Palette,
) -> Vec<String> {
    expected
        .iter()
        .zip(got)
        .enumerate()
        .filter(|(_, (wanted, found))| wanted != found)
        .map(|(i, (&wanted, &found))| colour_mismatch(what, i, wanted, found))
        .collect()
}

fn colour_mismatch(what: &str, i: usize, wanted: Colour, found: Colour) -> String {
    format!(
        "{what} {i}: expected {:04X}, got {:04X}",
        wanted.bits(),
        found.bits()
    )
}

fn start_mismatches(row: &StartOutRow, handed: &NewGameStart, goal: &Palette) -> Vec<String> {
    let GoalAfter::Kept = row.goal;
    let expected = NewGameStart {
        place: row.place,
        prior_centre: row.prior,
        facing: row.facing,
        view: row.view,
        remembered: row.remembers,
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
    let NewGameBegun {
        state,
        start: handed,
    } = new_game_begins(brightness, handed_goal.clone(), &start(inputs));
    let expected = vector.after.state();
    let after_wrong = if state == expected {
        None
    } else {
        Some(format!("after: expected {expected:?}, got {state:?}"))
    };
    let output = vector.output.as_ref().unwrap();
    let expected_goal = goal_after(&handed_goal, output.goal_at.as_ref());
    let wrong = after_wrong
        .into_iter()
        .chain(start_mismatches(
            output.start.as_ref().unwrap(),
            &handed,
            &expected_goal,
        ))
        .collect();
    let only_start = "the new game's beginning reports only its start";
    assert_eq!(output.arrives, None, "{only_start}");
    assert_eq!(output.status_bar, None, "{only_start}");
    assert_eq!(output.now.as_ref().map(Vec::len), None, "{only_start}");
    wrong
}

fn run_frame(vector: &Vector, mut state: ArrivalState) -> Vec<String> {
    let rules = match vector.rules.as_ref() {
        Some(row) => Rules { rhythm: row.rhythm },
        None => Rules::REFERENCE,
    };
    let inputs = vector.inputs.as_ref();
    let suit = inputs
        .and_then(|row| row.suit)
        .unwrap_or(SeenColours::BLACK);
    let goal_before = goal(inputs.and_then(|row| row.colours.as_ref()));
    let report = ArrivalScene {
        start: start(inputs),
        suit,
        goal: goal_before.clone(),
        rules,
    }
    .step(&mut state, news(inputs), &owner_sets());
    let state_wrong = state_mismatches(state, vector.after.state(), &report);
    let output = vector.output.as_ref();
    if let Some(o) = output {
        assert_eq!(o.start, None, "start is for begins only");
        assert_eq!(
            o.goal.as_ref().and(o.goal_at.as_ref()).map(Vec::len),
            None,
            "a goal kept lists no goal colour"
        );
    }
    let expected_goal = goal_after(&goal_before, output.and_then(|o| o.goal_at.as_ref()));
    let goal_now = goal_now(&report, &goal_before);
    state_wrong
        .into_iter()
        .flatten()
        .chain(palette_mismatches("goal", &expected_goal, &goal_now))
        .chain(output_mismatches(output, &report, &goal_now))
        .collect()
}

fn state_mismatches(
    state: ArrivalState,
    expected: ArrivalState,
    report: &ArrivalReport,
) -> [Option<String>; 2] {
    let after_wrong = if state == expected {
        None
    } else {
        Some(format!("after: expected {expected:?}, got {state:?}"))
    };
    let brightness_wrong = if report.brightness == expected.brightness {
        None
    } else {
        Some(format!("brightness: got {:?}", report.brightness))
    };
    [after_wrong, brightness_wrong]
}

fn goal_now(report: &ArrivalReport, goal_before: &Palette) -> Palette {
    match report.status_bar_up.as_ref() {
        Some(up) => up.goal.clone(),
        None => goal_before.clone(),
    }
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

fn read_file() -> VectorFile {
    vector_file::load("screens-arrival").expect("the arrival vectors decode")
}

fn saved_vectors() -> vector_file::NonEmpty<saved_arrival::SavedVector> {
    read_file().saved_vector
}

#[test]
fn every_saved_arrival_vector_passes() {
    let _ = vector_file::for_each_case(&saved_vectors(), saved_arrival::check)
        .expect("the vector suite contains cases");
}

fn vectors() -> Vec<Vector> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Extra {
        vector: vector_file::NonEmpty<Vector>,
    }
    let extra: Extra = toml::from_str(FADE_ENDPOINT_VECTORS).unwrap();
    read_file().vector.into_iter().chain(extra.vector).collect()
}

#[test]
fn every_vector_passes() {
    let _ = vector_file::check_cases(
        vectors()
            .iter()
            .map(|vector| vector_file::case_result(vector.id.as_str(), &run(vector))),
    )
    .expect("every vector case passes");
}

#[test]
fn a_continued_vector_starts_where_its_previous_frame_ended() {
    let vectors = vectors();
    let by_name: std::collections::BTreeMap<_, _> = vectors
        .iter()
        .enumerate()
        .map(|(index, vector)| (&vector.id, index))
        .collect();
    for (index, vector) in vectors.iter().enumerate() {
        assert_eq!(
            by_name.get(&vector.id),
            Some(&index),
            "duplicate arrival vector {}",
            vector.id.as_str()
        );
    }
    for (vector, previous) in vectors
        .iter()
        .filter_map(|vector| Some((vector, vector.continues.as_ref()?)))
    {
        let previous_row = by_name
            .get(previous)
            .and_then(|&index| vectors.get(index))
            .expect("unknown preceding vector");
        assert_eq!(
            previous_row.after.state(),
            vector.before.unwrap().state(),
            "{}",
            vector.id.as_str()
        );
    }
}

#[test]
fn an_arrival_requires_its_source_and_at_least_one_entry() {
    let frame = r#"
        id = "one"
        before = { stage = "FadingIn", level = 0, screen = "Blanked", count = 1 }
        after = { stage = "FadingIn", level = 0, screen = "Blanked", count = 0 }
    "#;
    let source = r#"source = "constructed""#;
    let entries = r#"entries = ["PictureBrightens"]"#;
    assert_eq!(
        toml::from_str::<Vector>(&format!("{frame}{source}\n{entries}")).err(),
        None,
        "complete arrival"
    );
    assert_ne!(
        toml::from_str::<Vector>(&format!("{frame}{entries}")).err(),
        None,
        "arrival without a source"
    );
    assert_ne!(
        toml::from_str::<Vector>(&format!("{frame}{source}\nentries = []")).err(),
        None,
        "arrival without entries"
    );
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
        let _ = restored(vector.after.state());
    }
}

const LONGEST_FADE: u16 = 32_768;
const AFTER_LONGEST_FADE: u16 = LONGEST_FADE + 1;
const LAST_PAUSE_FRAME: u8 = 20;
const AFTER_PAUSE_END: u8 = LAST_PAUSE_FRAME + 1;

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
        assert_eq!(
            toml::from_str::<Loaded<FadeCount>>(&format!("value = {outside}"))
                .ok()
                .map(|loaded| loaded.value),
            None
        );
        assert_eq!(
            toml::from_str::<RulesRow>(&format!("rhythm = {outside}"))
                .ok()
                .map(|loaded| loaded.rhythm),
            None
        );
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
    for outside in [0, AFTER_PAUSE_END] {
        assert_eq!(PauseFrames::new(outside), None);
        assert_eq!(
            toml::from_str::<Loaded<PauseFrames>>(&format!("value = {outside}"))
                .ok()
                .map(|loaded| loaded.value),
            None
        );
    }
}
