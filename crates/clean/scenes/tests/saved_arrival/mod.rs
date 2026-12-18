// The `saved_vector` rows of screens-arrival: `ASavedArrivalBegins`, from the Options report to
// Playing. Scenes checks the Options release, the pending entry and its saved form, the first
// receiver work and what it carries, the refusal, and the arrival's progression to Playing. The
// fields read as `OwnedElsewhere` are flow's (owners, admission and first-work cuts) or
// production's (the live clock, random value, video, cartridge and battery), and are checked
// there.

use core::num::Wrapping;

use enum_map::EnumMap;
use hud::Countdown;
use render::light::{FadeCount, Level, ScreenLight};
use rooms::{NamedStart, RoomLoadRequest};
use save_files::{
    ContentFlags, Destination, Gear, NO_PLAY_TIME, PlayerProfile, Progress, RememberedMaps,
    RestartPoint, RetainedWords, RunSnapshot, SavedStart, Stored, StoredArea, UnnamedParts,
    blank_maps,
};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use scenes::arrival::{ArrivalScene, LoadingNews, Rules, SavedArrival, SavedArrivalBegun, Start};
use scenes::menu::FrameEnd;
use scenes::options::{self, OptionsItem, OptionsStage, OptionsState, WayOut};
use serde::Deserialize;
use serde::de::IgnoredAny as OwnedElsewhere;
use types::options::{FileBegins, Language, Settings, SpecialSetting};
use types::save_files::{Binding, Control, OpaqueValue, default_controls};
use types::supplies::{Ammo, ReserveMode, Selectable, Stock};
use types::{
    Area, ControllerButton, Facing, Pair, PlayFrames, PlayHours, PlayMinutes, PlaySeconds,
    PlayTime, Set, StationId,
};

const SAVED_ENTRY: &str = "ASavedArrivalBegins";

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedVector {
    id: String,
    #[serde(rename = "source")]
    _source: Source,
    entries: Vec<String>,
    report: WayOut,
    selected: FileBegins,
    saved_location: Option<LocationRow>,
    stored_settings: Option<SettingsRow>,
    final_settings: Option<SettingsRow>,
    profile: Option<ProfileRow>,
    progress: Option<ProgressRow>,
    #[serde(rename = "live")]
    _live: Option<OwnedElsewhere>,
    expected_pending: Option<PendingRow>,
    prior: Option<PriorRow>,
    expected_refused: Option<PriorRow>,
    restore_after: Option<u32>,
    begin: Option<BeginRow>,
    retained_restart: Option<LocationRow>,
    installed_settings: Option<SettingsRow>,
    installed_profile: Option<ProfileRow>,
    installed_progress: Option<ProgressRow>,
    carried: Option<CarriedRow>,
    completion_inputs: Option<Vec<CompletionInput>>,
    #[serde(rename = "battery")]
    _battery: Option<OwnedElsewhere>,
    completion: Option<CompletionRow>,
    cuts: Vec<CutRow>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct LocationRow {
    area: Area,
    station: StationId,
}

impl LocationRow {
    const fn restart(self, destination: Destination) -> RestartPoint {
        RestartPoint {
            destination,
            area: StoredArea::Known(self.area),
            station: self.station,
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct SettingsRow {
    language: Language,
    moonwalk: SpecialSetting,
    weapon_reset: Option<SpecialSetting>,
}

impl SettingsRow {
    fn settings(self) -> Settings {
        Settings {
            language: self.language,
            weapon_reset: self.weapon_reset.unwrap_or_default(),
            moonwalk: self.moonwalk,
        }
    }
}

type PlayTimeRow = (PlayHours, PlayMinutes, PlaySeconds, PlayFrames);

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct ProfileRow {
    energy: u16,
    energy_capacity: Option<u16>,
    missiles: Option<u16>,
    missiles_capacity: Option<u16>,
    jump: Option<ControllerButton>,
    play_time: Option<PlayTimeRow>,
    retained_word: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProgressRow {
    item_count: u16,
    remembered_area: Area,
    remembered_cells: Vec<u8>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CarriedRow {
    #[serde(rename = "frame")]
    _frame: OwnedElsewhere,
    #[serde(rename = "random")]
    _random: OwnedElsewhere,
    #[serde(rename = "slot")]
    _slot: OwnedElsewhere,
    #[serde(rename = "video_marker")]
    _video_marker: OwnedElsewhere,
    retained_word: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingRow {
    #[serde(rename = "owner")]
    _owner: OwnedElsewhere,
    #[serde(rename = "admission")]
    _admission: OwnedElsewhere,
    #[serde(rename = "first_work")]
    _first_work: OwnedElsewhere,
    restart: LocationRow,
    stored_settings: SettingsRow,
    final_settings: SettingsRow,
    profile: ProfileRow,
    #[serde(rename = "live")]
    _live: OwnedElsewhere,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum OptionsStageRow {
    Leaving,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct OptionsRow {
    stage: OptionsStageRow,
    level: Level,
    moonwalk: SpecialSetting,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PriorRow {
    options: OptionsRow,
    #[serde(rename = "cartridge")]
    _cartridge: OwnedElsewhere,
    #[serde(rename = "clock")]
    _clock: OwnedElsewhere,
    #[serde(rename = "video_marker")]
    _video_marker: OwnedElsewhere,
}

#[derive(Deserialize, Clone, Copy)]
enum ScreenRow {
    Blanked,
}

#[derive(Deserialize, Clone, Copy)]
enum BarRow {
    NotBegun,
}

#[derive(Deserialize, Clone, Copy)]
enum PictureRow {
    GameplayPreparation,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct BeginRow {
    stage: ArrivalStage,
    screen: ScreenRow,
    level: Level,
    count: FadeCount,
    bar: BarRow,
    area: Area,
    station: StationId,
    start: NamedStart,
    countdown: Countdown,
    picture: PictureRow,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "bool")]
enum Light {
    BelowFull,
    Full,
}

impl From<bool> for Light {
    fn from(full: bool) -> Self {
        if full { Self::Full } else { Self::BelowFull }
    }
}

impl Light {
    fn of(screen: ScreenLight) -> Self {
        (screen == ScreenLight::FULL).into()
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct CompletionInput {
    cut: u32,
    full_light: Light,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RoomHandOnRow {
    cut: u32,
    #[serde(rename = "owner")]
    _owner: OwnedElsewhere,
    #[serde(rename = "admission")]
    _admission: OwnedElsewhere,
    #[serde(rename = "first_work")]
    _first_work: OwnedElsewhere,
    room: NamedStart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompletionRow {
    handons: Vec<RoomHandOnRow>,
    #[serde(rename = "first_room_work")]
    _first_room_work: OwnedElsewhere,
    #[serde(rename = "requests")]
    _requests: OwnedElsewhere,
    #[serde(rename = "receipts")]
    _receipts: OwnedElsewhere,
    #[serde(rename = "pending_write")]
    _pending_write: OwnedElsewhere,
    #[serde(rename = "battery")]
    _battery: OwnedElsewhere,
    work_count: u32,
    #[serde(rename = "battery_writes")]
    _battery_writes: OwnedElsewhere,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "bool")]
enum Held {
    Consumed,
    Pending,
}

impl From<bool> for Held {
    fn from(pending: bool) -> Self {
        if pending {
            Self::Pending
        } else {
            Self::Consumed
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutRow {
    cut: u32,
    #[serde(rename = "owner")]
    _owner: OwnedElsewhere,
    pending: Held,
    work_count: u32,
    #[serde(rename = "battery_writes")]
    _battery_writes: OwnedElsewhere,
}

// TOML holds no `None` inside an enum, so the invented file has a weapon selected and its
// pending entry saves through the vector's own format.
const SELECTED_WEAPON: Selectable = Selectable::GrappleBeam;
const NO_STOCK: Stock = Stock {
    count: 0,
    capacity: 0,
};
const UNSET_DIRECTION: Binding = Binding::Unrecognized(OpaqueValue::Word(0));
const STATION_ZERO: LocationRow = LocationRow {
    area: Area::Ceres,
    station: StationId(0),
};
const STATION_PLACE: Pair<Wrapping<u16>> = Pair {
    x: Wrapping(0x0080),
    y: Wrapping(0x0048),
};
const STATION_VIEW: Pair<Wrapping<u16>> = Pair {
    x: Wrapping(0x0000),
    y: Wrapping(0x0100),
};
const LEAVING_LEVEL: u8 = 1;
const LONGEST_ARRIVAL: usize = 1_000;

fn no_gear() -> Gear {
    Gear {
        items: EnumMap::default(),
        beams: EnumMap::default(),
        unnamed: UnnamedParts::NONE,
    }
}

fn base_profile(stored: Settings) -> PlayerProfile {
    PlayerProfile {
        owned: no_gear(),
        in_use: no_gear(),
        controls: default_controls(),
        directions: EnumMap::from_fn(|_| UNSET_DIRECTION),
        settings: stored,
        energy: NO_STOCK,
        reserves: NO_STOCK,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::from_fn(|_: Ammo| NO_STOCK),
        weapon: Stored::Known(Some(SELECTED_WEAPON)),
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::new()),
    }
}

fn apply_profile(profile: &mut PlayerProfile, row: ProfileRow) {
    profile.energy.count = row.energy;
    if let Some(capacity) = row.energy_capacity {
        profile.energy.capacity = capacity;
    }
    let missiles = &mut profile.ammunition[Ammo::Missiles];
    if let Some(count) = row.missiles {
        missiles.count = count;
    }
    if let Some(capacity) = row.missiles_capacity {
        missiles.capacity = capacity;
    }
    if let Some(button) = row.jump {
        profile.controls[Control::Jump] = Binding::Button(button);
    }
    if let Some((hours, minutes, seconds, frames)) = row.play_time {
        profile.play_time = PlayTime {
            hours,
            minutes,
            seconds,
            frames,
        };
    }
    if let Some(word) = row.retained_word {
        profile.retained = RetainedWords(Vec::from([word]));
    }
}

fn progress(row: Option<&ProgressRow>) -> (Progress, RememberedMaps) {
    let mut maps = blank_maps();
    let mut progress = Progress {
        events: Set::default(),
        bosses: EnumMap::default(),
        item_count: 0,
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: Set::default(),
        pass_through: RetainedWords(Vec::new()),
    };
    if let Some(row) = row {
        progress.item_count = row.item_count;
        let cells = maps[row.remembered_area].as_mut_slice();
        cells[..row.remembered_cells.len()].copy_from_slice(&row.remembered_cells);
    }
    (progress, maps)
}

const fn destination(selected: FileBegins) -> Destination {
    match selected {
        FileBegins::Intro => Destination::Intro,
        FileBegins::Escape => Destination::ZebesFlight,
        FileBegins::CeresArrival => Destination::CeresArrival,
        FileBegins::InPlay => Destination::InPlay,
    }
}

fn final_settings(vector: &SavedVector) -> Settings {
    vector
        .final_settings
        .map_or_else(Settings::default, SettingsRow::settings)
}

fn saved_start(vector: &SavedVector) -> SavedStart {
    let stored = vector
        .stored_settings
        .map_or_else(Settings::default, SettingsRow::settings);
    let mut profile = base_profile(stored);
    if let Some(row) = vector.profile {
        apply_profile(&mut profile, row);
    }
    let (progress, maps) = progress(vector.progress.as_ref());
    let location = vector.saved_location.unwrap_or(STATION_ZERO);
    SavedStart {
        run: Box::new(RunSnapshot {
            profile,
            progress,
            maps,
            restart: location.restart(destination(vector.selected)),
            tail: RetainedWords(Vec::new()),
        }),
        settings: final_settings(vector),
    }
}

fn station_content() -> Start {
    Start {
        place: STATION_PLACE,
        view: STATION_VIEW,
        station: STATION_ZERO.station,
        own: super::row_colours(None),
    }
}

fn options_before_the_report(vector: &SavedVector) -> OptionsState {
    let begins = vector.report.file_begins().expect("a report into the game");
    let (level, settings) = vector.prior.as_ref().map_or_else(
        || (Level::new(LEAVING_LEVEL).unwrap(), final_settings(vector)),
        |prior| {
            let settings = Settings {
                moonwalk: prior.options.moonwalk,
                ..Settings::default()
            };
            (prior.options.level, settings)
        },
    );
    OptionsState {
        stage: OptionsStage::Leaving {
            cursor: OptionsItem::StartGame,
            begins,
        },
        screen: ScreenLight::Lit(level),
        settings,
    }
}

fn options_row(state: OptionsState) -> OptionsRow {
    let OptionsStage::Leaving { .. } = state.stage else {
        panic!("Options left its leave: {:?}", state.stage);
    };
    OptionsRow {
        stage: OptionsStageRow::Leaving,
        level: state.screen.level(),
        moonwalk: state.settings.moonwalk,
    }
}

fn saved_and_restored(entry: &SavedArrival) -> SavedArrival {
    let saved = toml::to_string(entry).unwrap();
    let restored: SavedArrival = toml::from_str(&saved).unwrap();
    assert_eq!(&restored, entry, "the pending entry restores as it is");
    restored
}

// Options' last finished frame gives its report; the release reads that report, the selected
// file and the Options picture's light. A refused release hands the file back, and the caller
// keeps the Options it held before the frame.
fn report_cut(vector: &SavedVector, before: OptionsState) -> Result<SavedArrival, SavedStart> {
    let mut candidate = before;
    let begins = vector.report.file_begins().unwrap();
    options::step(
        &mut candidate,
        FrameEnd::OneFinished(Set::default()),
        begins,
    )
    .expect("a frame of the leave");
    assert_eq!(
        candidate.stage,
        OptionsStage::HandedOn(vector.report),
        "{}: the report",
        vector.id
    );
    SavedArrival::released(vector.report, saved_start(vector), candidate.screen)
}

fn check_settings(id: &str, what: &str, expected: Option<SettingsRow>, got: Settings) {
    if let Some(row) = expected {
        assert_eq!(got, row.settings(), "{id}: {what}");
    }
}

fn check_profile(id: &str, expected: Option<ProfileRow>, got: &PlayerProfile) {
    let Some(row) = expected else {
        return;
    };
    let mut wanted = got.clone();
    apply_profile(&mut wanted, row);
    assert_eq!(got, &wanted, "{id}: the profile");
}

fn check_pending(vector: &SavedVector, entry: &SavedArrival) {
    let Some(row) = &vector.expected_pending else {
        return;
    };
    let id = &vector.id;
    assert_eq!(
        entry.light,
        ScreenLight::BLACK,
        "{id}: the blank screen kept"
    );
    let run = &entry.start.run;
    let restart = row.restart.restart(Destination::CeresArrival);
    assert_eq!(run.restart, restart, "{id}: restart");
    check_settings(
        id,
        "stored",
        Some(row.stored_settings),
        run.profile.settings,
    );
    check_settings(id, "final", Some(row.final_settings), entry.start.settings);
    check_profile(id, Some(row.profile), &run.profile);
}

fn check_refused(vector: &SavedVector, before: OptionsState, returned: &SavedStart) {
    let id = &vector.id;
    let row = vector.expected_refused.as_ref().expect("a refusal");
    assert_eq!(returned, &saved_start(vector), "{id}: the file handed back");
    assert_eq!(options_row(before), row.options, "{id}: Options kept");
}

const fn screen(row: ScreenRow, level: Level) -> ScreenLight {
    match row {
        ScreenRow::Blanked => ScreenLight::Blank(level),
    }
}

const fn bar(row: BarRow) -> StatusBarWait {
    match row {
        BarRow::NotBegun => StatusBarWait::NotBegun,
    }
}

fn check_begin(vector: &SavedVector, begun: &SavedArrivalBegun) {
    let Some(row) = &vector.begin else {
        return;
    };
    let id = &vector.id;
    let expected = ArrivalState {
        stage: row.stage,
        brightness: screen(row.screen, row.level),
        count: row.count,
        status_bar: bar(row.bar),
    };
    assert_eq!(begun.state, expected, "{id}: the arrival begins");
    assert_eq!(begun.station.area, row.area, "{id}: area");
    assert_eq!(begun.station.station, row.station, "{id}: station");
    assert_eq!(
        begun.start.station, row.station,
        "{id}: the start's station"
    );
    let request = RoomLoadRequest::Named(row.start);
    assert_eq!(begun.station.load, request, "{id}: the station request");
    assert_eq!(begun.countdown, row.countdown, "{id}: countdown");
    let PictureRow::GameplayPreparation = row.picture;
    let content = station_content();
    assert_eq!(begun.start.place, content.place, "{id}: her place");
    assert_eq!(
        begun.start.prior_centre, content.place,
        "{id}: prior centre"
    );
    assert_eq!(begun.start.remembered, content.place, "{id}: remembered");
    assert_eq!(begun.start.view, content.view, "{id}: view");
    assert_eq!(begun.start.facing, Facing::Screen, "{id}: facing");
}

fn check_carried(vector: &SavedVector, begun: &SavedArrivalBegun) {
    let id = &vector.id;
    check_begin(vector, begun);
    let run = &begun.run.run;
    if let Some(location) = vector.retained_restart {
        let restart = location.restart(Destination::CeresArrival);
        assert_eq!(run.restart, restart, "{id}: the retained restart point");
    }
    check_settings(
        id,
        "installed",
        vector.installed_settings,
        begun.run.settings,
    );
    check_profile(id, vector.installed_profile, &run.profile);
    if let Some(row) = &vector.installed_progress {
        assert_eq!(run.progress.item_count, row.item_count, "{id}: items");
        let cells = &run.maps[row.remembered_area].as_slice()[..row.remembered_cells.len()];
        assert_eq!(
            cells,
            row.remembered_cells.as_slice(),
            "{id}: remembered map"
        );
        let ceres = run.maps[Area::Ceres].as_slice();
        assert!(ceres.iter().all(|&cell| cell == 0), "{id}: Ceres's map");
    }
    if let Some(word) = vector.carried.as_ref().and_then(|row| row.retained_word) {
        assert_eq!(run.profile.retained.0, [word], "{id}: retained word");
    }
    assert_eq!(
        begun.run,
        saved_start(vector),
        "{id}: the whole run carried"
    );
}

fn loading_news(state: ArrivalState) -> Set<LoadingNews> {
    let mut news = Set::default();
    match (state.stage, state.status_bar) {
        (ArrivalStage::Preparing, StatusBarWait::NotBegun) => {
            news[LoadingNews::MusicPauseBegins] = true;
        }
        (ArrivalStage::Preparing, StatusBarWait::Up) => news[LoadingNews::StartReady] = true,
        _ => {}
    }
    news
}

// The arrival's lights frame by frame from its first work until the frame play begins.
fn lights_to_playing(begun: &SavedArrivalBegun) -> Vec<ScreenLight> {
    let content = station_content();
    let suit = super::suit_colours(None);
    let sets = super::owner_sets();
    let goal = super::goal(None);
    let scene = ArrivalScene {
        start: &content,
        suit: &suit,
        sets: &sets,
        rules: Rules::REFERENCE,
    };
    let mut state = begun.state;
    let mut lights = Vec::new();
    for _ in 0..LONGEST_ARRIVAL {
        let news = loading_news(state);
        let report = scene.step(&mut state, news, &goal);
        lights.push(report.brightness);
        if report.play_begins() {
            assert_eq!(
                scene.step(&mut state, Set::default(), &goal).brightness,
                report.brightness
            );
            return lights;
        }
    }
    panic!("the arrival reaches Playing");
}

fn check_progression(vector: &SavedVector, begun: &SavedArrivalBegun, work_count: u32) {
    let id = &vector.id;
    let lights = lights_to_playing(begun);
    let (last, fading) = lights.split_last().unwrap();
    assert_eq!(
        Light::of(*last),
        Light::Full,
        "{id}: play begins at full light"
    );
    assert!(
        fading
            .iter()
            .all(|&light| Light::of(light) == Light::BelowFull),
        "{id}"
    );
    let Some(row) = &vector.completion else {
        return;
    };
    let inputs = vector
        .completion_inputs
        .as_ref()
        .expect("completion inputs");
    let playing = inputs
        .iter()
        .position(|input| input.full_light == Light::Full)
        .expect("a full-light cut");
    for (input, light) in inputs[..playing].iter().rev().zip(fading.iter().rev()) {
        assert_eq!(
            Light::of(*light),
            input.full_light,
            "{id}: cut {}",
            input.cut
        );
    }
    let [handon] = row.handons.as_slice() else {
        panic!("{id}: one room hand-on");
    };
    assert_eq!(
        handon.cut, inputs[playing].cut,
        "{id}: play begins on the hand-on cut"
    );
    let request = RoomLoadRequest::Named(handon.room);
    assert_eq!(begun.station.load, request, "{id}: the room handed on");
    assert_eq!(work_count, row.work_count, "{id}: receiver starts");
}

struct Receiver {
    pending: Option<SavedArrival>,
    begun: Option<SavedArrivalBegun>,
    work_count: u32,
}

impl Receiver {
    fn opportunity(&mut self) {
        let Some(entry) = self.pending.take() else {
            return;
        };
        let kept = entry.clone();
        let begun = entry.begin(&station_content(), super::goal(None));
        assert_eq!(begun, kept.begin(&station_content(), super::goal(None)));
        self.begun = Some(begun);
        self.work_count = self.work_count.checked_add(1).unwrap();
    }

    fn check_row(&self, id: &str, row: &CutRow) {
        let held = Held::from(self.pending.is_some());
        assert_eq!(held, row.pending, "{id}: cut {} pending", row.cut);
        assert_eq!(
            self.work_count, row.work_count,
            "{id}: cut {} work",
            row.cut
        );
    }
}

pub fn check(vector: &SavedVector) {
    let id = &vector.id;
    assert_eq!(vector.entries, [SAVED_ENTRY], "{id}");
    let before = options_before_the_report(vector);
    let (report_row, later_rows) = vector.cuts.split_first().expect("the report cut");
    let pending = match report_cut(vector, before) {
        Ok(entry) => {
            check_pending(vector, &entry);
            Some(saved_and_restored(&entry))
        }
        Err(returned) => {
            check_refused(vector, before, &returned);
            None
        }
    };
    let mut receiver = Receiver {
        pending,
        begun: None,
        work_count: 0,
    };
    receiver.check_row(id, report_row);
    for row in later_rows {
        if vector.restore_after.is_some_and(|after| after < row.cut) {
            receiver.pending = receiver.pending.as_ref().map(saved_and_restored);
        }
        receiver.opportunity();
        receiver.check_row(id, row);
    }
    if let Some(begun) = &receiver.begun {
        check_carried(vector, begun);
        check_progression(vector, begun, receiver.work_count);
    }
}
