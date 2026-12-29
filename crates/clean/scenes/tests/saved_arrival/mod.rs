use core::num::Wrapping;
use core::ops::ControlFlow;

use enum_map::EnumMap;
use hud::Countdown;
use render::light::{FadeCount, Level, ScreenLight};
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
use serde::de;
use types::NamedStart;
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
pub(crate) struct SavedVector {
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
    _live: Option<de::IgnoredAny>,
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
    #[serde(rename = "battery")]
    _battery: Option<de::IgnoredAny>,
    completion: Option<CompletionRow>,
    cuts: vector_file::NonEmpty<CutRow>,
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

#[derive(Deserialize, Clone, Copy)]
struct PlayTimeRow {
    hours: PlayHours,
    minutes: PlayMinutes,
    seconds: PlaySeconds,
    frames: PlayFrames,
}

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
    _frame: de::IgnoredAny,
    #[serde(rename = "random")]
    _random: de::IgnoredAny,
    #[serde(rename = "slot")]
    _slot: de::IgnoredAny,
    #[serde(rename = "video_marker")]
    _video_marker: de::IgnoredAny,
    retained_word: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingRow {
    #[serde(rename = "owner")]
    _owner: de::IgnoredAny,
    #[serde(rename = "admission")]
    _admission: de::IgnoredAny,
    #[serde(rename = "first_work")]
    _first_work: de::IgnoredAny,
    restart: LocationRow,
    stored_settings: SettingsRow,
    final_settings: SettingsRow,
    profile: ProfileRow,
    #[serde(rename = "live")]
    _live: de::IgnoredAny,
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
    _cartridge: de::IgnoredAny,
    #[serde(rename = "clock")]
    _clock: de::IgnoredAny,
    #[serde(rename = "video_marker")]
    _video_marker: de::IgnoredAny,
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
enum Light {
    BelowFull,
    Full,
}

impl Light {
    fn of(screen: ScreenLight) -> Self {
        if screen == ScreenLight::FULL {
            Self::Full
        } else {
            Self::BelowFull
        }
    }
}

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct CompletionInput {
    cut: u32,
    light: Light,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HandOnRow {
    cut: u32,
    #[serde(rename = "owner")]
    _owner: de::IgnoredAny,
    #[serde(rename = "admission")]
    _admission: de::IgnoredAny,
    #[serde(rename = "first_work")]
    _first_work: de::IgnoredAny,
    room: NamedStart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompletionRow {
    lights: [CompletionInput; 3],
    handons: [HandOnRow; 1],
    #[serde(rename = "first_room_work")]
    _first_room_work: de::IgnoredAny,
    #[serde(rename = "requests")]
    _requests: de::IgnoredAny,
    #[serde(rename = "receipts")]
    _receipts: de::IgnoredAny,
    #[serde(rename = "save_write")]
    _save_write: de::IgnoredAny,
    #[serde(rename = "battery")]
    _battery: de::IgnoredAny,
    work_count: u32,
    #[serde(rename = "battery_writes")]
    _battery_writes: de::IgnoredAny,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum ArrivalWork {
    Idle,
    Pending,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CutRow {
    cut: u32,
    #[serde(rename = "owner")]
    _owner: de::IgnoredAny,
    arrival_work: ArrivalWork,
    work_count: u32,
    #[serde(rename = "battery_writes")]
    _battery_writes: de::IgnoredAny,
}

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
    x: Wrapping(128),
    y: Wrapping(72),
};
const STATION_VIEW: Pair<Wrapping<u16>> = Pair {
    x: Wrapping(0),
    y: Wrapping(256),
};
const LEAVING_LEVEL: u8 = 1;
const LONGEST_ARRIVAL: usize = 1_000;

fn no_gear() -> Gear {
    Gear {
        items: types::Set::default(),
        beams: types::Set::default(),
        unnamed: UnnamedParts::NONE,
    }
}

fn base_profile(stored: Settings) -> PlayerProfile {
    PlayerProfile {
        owned: no_gear(),
        in_use: no_gear(),
        controls: default_controls(),
        directions: EnumMap::from_array(std::array::repeat(UNSET_DIRECTION)),
        settings: stored,
        energy: NO_STOCK,
        reserves: NO_STOCK,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::from_array(std::array::repeat(NO_STOCK)),
        weapon: Stored::Known(Some(SELECTED_WEAPON)),
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::new()),
    }
}

fn row_stock(row: &ProfileRow, ammo: Ammo, stock: Stock) -> Stock {
    match ammo {
        Ammo::Missiles => Stock {
            count: match row.missiles {
                Some(count) => count,
                None => stock.count,
            },
            capacity: match row.missiles_capacity {
                Some(capacity) => capacity,
                None => stock.capacity,
            },
        },
        Ammo::SuperMissiles | Ammo::PowerBombs => stock,
    }
}

fn row_binding(row: &ProfileRow, control: Control, binding: Binding) -> Binding {
    match (control, row.jump) {
        (Control::Jump, Some(button)) => Binding::Button(button),
        _ => binding,
    }
}

fn with_profile_row(profile: PlayerProfile, row: ProfileRow) -> PlayerProfile {
    let ammunition = profile
        .ammunition
        .map(|ammo, stock| row_stock(&row, ammo, stock));
    let controls = profile
        .controls
        .map(|control, binding| row_binding(&row, control, binding));
    PlayerProfile {
        ammunition,
        controls,
        energy: Stock {
            count: row.energy,
            capacity: match row.energy_capacity {
                Some(capacity) => capacity,
                None => profile.energy.capacity,
            },
        },
        play_time: match row.play_time {
            Some(PlayTimeRow {
                hours,
                minutes,
                seconds,
                frames,
            }) => PlayTime {
                hours,
                minutes,
                seconds,
                frames,
            },
            None => profile.play_time,
        },
        retained: match row.retained_word {
            Some(word) => RetainedWords(Vec::from([word])),
            None => profile.retained,
        },
        ..profile
    }
}

fn progress(row: Option<&ProgressRow>) -> Progress {
    Progress {
        events: Set::default(),
        bosses: EnumMap::default(),
        item_count: row.map(|entry| entry.item_count).unwrap_or_default(),
        items: ContentFlags::default(),
        changed_locations: ContentFlags::default(),
        doors: ContentFlags::default(),
        stations: ContentFlags::default(),
        elevators: ContentFlags::default(),
        maps_collected: Set::default(),
        pass_through: RetainedWords(Vec::new()),
    }
}

fn maps(row: Option<&ProgressRow>) -> RememberedMaps {
    let mut maps = blank_maps();
    if let Some(entry) = row {
        let cells = maps[entry.remembered_area].as_mut_slice();
        cells
            .get_mut(..entry.remembered_cells.len())
            .expect("the remembered cells fit the map")
            .copy_from_slice(&entry.remembered_cells);
    }
    maps
}

const fn destination(selected: FileBegins) -> Destination {
    match selected {
        FileBegins::Intro => Destination::Intro,
        FileBegins::Escape => Destination::ZebesFlight,
        FileBegins::CeresArrival => Destination::CeresArrival,
        FileBegins::InPlay => Destination::InPlay,
    }
}

fn read_settings(row: Option<SettingsRow>) -> Settings {
    let Some(entry) = row else {
        return Settings::default();
    };
    entry.settings()
}

fn final_settings(vector: &SavedVector) -> Settings {
    read_settings(vector.final_settings)
}

fn saved_start(vector: &SavedVector) -> SavedStart {
    let base = base_profile(read_settings(vector.stored_settings));
    let profile = match vector.profile {
        Some(row) => with_profile_row(base, row),
        None => base,
    };
    let progress_row = vector.progress.as_ref();
    let remembered = maps(progress_row);
    let progress = progress(progress_row);
    let location = vector.saved_location.unwrap_or(STATION_ZERO);
    SavedStart {
        run: Box::new(RunSnapshot {
            profile,
            progress,
            maps: remembered,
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
        own: render::RowColours::BLACK,
    }
}

fn pre_release_options(vector: &SavedVector) -> OptionsState {
    let begins = vector.report.file_begins().expect("a report into the game");
    let stage = OptionsStage::Leaving {
        cursor: OptionsItem::StartGame,
        begins,
    };
    match &vector.prior {
        None => OptionsState {
            stage,
            screen: ScreenLight::Lit(Level::new(LEAVING_LEVEL).unwrap()),
            settings: final_settings(vector),
        },
        Some(prior) => OptionsState {
            stage,
            screen: ScreenLight::Lit(prior.options.level),
            settings: Settings {
                moonwalk: prior.options.moonwalk,
                ..Settings::default()
            },
        },
    }
}

const fn options_stage_row(stage: OptionsStage) -> Option<OptionsStageRow> {
    match stage {
        OptionsStage::Leaving { .. } => Some(OptionsStageRow::Leaving),
        OptionsStage::Loading(_)
        | OptionsStage::Brightening(_)
        | OptionsStage::Choosing(_)
        | OptionsStage::Special(_)
        | OptionsStage::DissolvingOut(_)
        | OptionsStage::DissolvingIn(_)
        | OptionsStage::Returning(_)
        | OptionsStage::HandedOn(_) => None,
    }
}

fn options_row(state: OptionsState) -> OptionsRow {
    let row = options_stage_row(state.stage);
    assert_ne!(row, None, "Options left its leave: {:?}", state.stage);
    OptionsRow {
        stage: row.expect("Options left its leave"),
        level: state.screen.level(),
        moonwalk: state.settings.moonwalk,
    }
}

fn roundtrip_arrival(entry: &SavedArrival) -> SavedArrival {
    let saved = toml::to_string(entry).unwrap();
    let restored: SavedArrival = toml::from_str(&saved).unwrap();
    assert_eq!(&restored, entry, "the pending entry restores as it is");
    restored
}

fn report_cut(vector: &SavedVector, before: OptionsState) -> Result<SavedArrival, SavedStart> {
    let mut candidate = before;
    let begins = vector.report.file_begins().unwrap();
    let _ = options::step(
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
    if let Some(row) = expected {
        let wanted = with_profile_row(got.clone(), row);
        assert_eq!(got, &wanted, "{id}: the profile");
    }
}

fn check_pending(vector: &SavedVector, entry: &SavedArrival) {
    if let Some(row) = &vector.expected_pending {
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
    if let Some(row) = &vector.begin {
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
        assert_eq!(
            begun.station.destination, row.start,
            "{id}: the station request"
        );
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
        let cells = run.maps[row.remembered_area].as_slice();
        assert_eq!(
            cells.get(..row.remembered_cells.len()),
            Some(row.remembered_cells.as_slice()),
            "{id}: remembered map"
        );
        let ceres = run.maps[Area::Ceres].as_slice();
        assert_eq!(
            ceres.iter().position(|&cell| cell != 0),
            None,
            "{id}: Ceres's map"
        );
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
            news.insert(LoadingNews::MusicPauseBegins);
        }
        (ArrivalStage::Preparing, StatusBarWait::Up) => news.insert(LoadingNews::StartReady),
        _ => {}
    }
    news
}

struct ArrivalLights {
    through_handoff: Vec<ScreenLight>,
    after_handoff: ScreenLight,
}

fn lights_to_playing(begun: &SavedArrivalBegun) -> ArrivalLights {
    let content = station_content();
    let suit = render::SeenColours::BLACK;
    let sets = super::owner_sets();
    let goal = super::goal(None);
    let scene = ArrivalScene {
        start: content,
        suit,
        goal,
        rules: Rules::REFERENCE,
    };
    let start = Arriving {
        state: begun.state,
        lights: Vec::new(),
    };
    let reached = (0..LONGEST_ARRIVAL).try_fold(start, |run, _| run.step(&scene, &sets));
    reached.break_value().expect("the arrival reaches Playing")
}

struct Arriving {
    state: ArrivalState,
    lights: Vec<ScreenLight>,
}

impl Arriving {
    fn step(
        self,
        scene: &ArrivalScene,
        sets: &render::OwnerSets,
    ) -> ControlFlow<ArrivalLights, Self> {
        let Self {
            mut state,
            mut lights,
        } = self;
        let news = loading_news(state);
        let report = scene.step(&mut state, news, sets);
        lights.push(report.brightness);
        if report.is_play_beginning() {
            let following = scene.step(&mut state, Set::default(), sets).brightness;
            assert_eq!(following, report.brightness);
            ControlFlow::Break(ArrivalLights {
                through_handoff: lights,
                after_handoff: following,
            })
        } else {
            ControlFlow::Continue(Self { state, lights })
        }
    }
}

fn check_light(id: &str, sample: CompletionInput, cut: Option<u32>, actual: ScreenLight) {
    assert_eq!(
        Some(sample.cut),
        cut,
        "{id}: expected a cut beside the hand-on"
    );
    assert_eq!(
        Light::of(actual),
        sample.light,
        "{id}: cut {} light",
        sample.cut
    );
}

fn check_progression(vector: &SavedVector, begun: &SavedArrivalBegun, work_count: u32) {
    let id = &vector.id;
    let ArrivalLights {
        through_handoff,
        after_handoff,
    } = lights_to_playing(begun);
    let (&last, fading) = through_handoff.split_last().unwrap();
    assert_eq!(
        Light::of(last),
        Light::Full,
        "{id}: play begins at full light"
    );
    assert_eq!(
        fading
            .iter()
            .position(|&light| Light::of(light) != Light::BelowFull),
        None,
        "{id}"
    );
    if let Some(row) = &vector.completion {
        let [handon] = &row.handons;
        let [before, at, after] = row.lights;
        let preceding = fading.last().copied().expect("play follows the fade");
        check_light(id, before, handon.cut.checked_sub(1), preceding);
        check_light(id, at, Some(handon.cut), last);
        check_light(id, after, handon.cut.checked_add(1), after_handoff);
        assert_eq!(
            begun.station.destination, handon.room,
            "{id}: the room handed on"
        );
        assert_eq!(work_count, row.work_count, "{id}: receiver starts");
    }
}

struct Receiver {
    pending: Option<SavedArrival>,
    begun: Option<SavedArrivalBegun>,
    work_count: u32,
}

impl Receiver {
    fn restore_pending(&mut self) {
        self.pending = self.pending.as_ref().map(roundtrip_arrival);
    }

    fn opportunity(&mut self) {
        if let Some(entry) = self.pending.take() {
            let kept = entry.clone();
            let begun = entry.begin(&station_content(), super::goal(None)).unwrap();
            assert_eq!(
                begun,
                kept.begin(&station_content(), super::goal(None)).unwrap()
            );
            self.begun = Some(begun);
            self.work_count = self.work_count.checked_add(1).unwrap();
        }
    }

    fn check_row(&self, id: &str, row: &CutRow) {
        let work = match &self.pending {
            Some(_) => ArrivalWork::Pending,
            None => ArrivalWork::Idle,
        };
        assert_eq!(work, row.arrival_work, "{id}: cut {} arrival work", row.cut);
        assert_eq!(
            self.work_count, row.work_count,
            "{id}: cut {} work",
            row.cut
        );
    }
}

pub(crate) fn check(vector: &SavedVector) {
    let id = &vector.id;
    assert_eq!(vector.entries, [SAVED_ENTRY], "{id}");
    let before = pre_release_options(vector);
    let report_row = vector.cuts.first();
    let pending = match report_cut(vector, before) {
        Ok(entry) => {
            check_pending(vector, &entry);
            Some(roundtrip_arrival(&entry))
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
    for row in vector.cuts.iter().skip(1) {
        if matches!(vector.restore_after, Some(after) if after < row.cut) {
            receiver.restore_pending();
        }
        receiver.opportunity();
        receiver.check_row(id, row);
    }
    if let Some(begun) = &receiver.begun {
        check_carried(vector, begun);
        check_progression(vector, begun, receiver.work_count);
    }
}

#[test]
#[should_panic(expected = "C-saved-no-write: cut 5 light")]
fn the_light_after_the_hand_on_is_compared() {
    let mut rows = super::saved_vectors();
    let vector = rows
        .iter_mut()
        .find(|row| row.completion.is_some())
        .unwrap();
    let [_, _, after] = &mut vector.completion.as_mut().unwrap().lights;
    after.light = Light::BelowFull;
    check(vector);
}
