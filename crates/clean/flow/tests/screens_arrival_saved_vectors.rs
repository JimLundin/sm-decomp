#![cfg(test)]

// The screens-arrival vectors of `ASavedArrivalBegins`, run from the Options report through
// flow's envelope into the arrival and on to the room. The other screens-arrival vectors run in
// scenes' own vector test, which leaves these to this one.

use core::num::Wrapping;

use enum_map::EnumMap;
use flow::modes::{Admission, FirstWork, HandOn, Mode, ModeEnd, file_start_end, hand_on};
use hud::Countdown;
use play::RoomEntry;
use render::light::{FadeCount, Level, ScreenLight};
use render::{Colour, OwnerSets, PALETTE_SLOTS, Palette, ROW_COLOURS, RowColours, SEEN_COLOURS};
use render::{SeenColours, SpriteSet};
use rooms::{NamedStart, RoomLoadRequest};
use save_files::{
    ContentFlags, Destination, Gear, NO_PLAY_TIME, PlayerProfile, Progress, RestartPoint,
    RetainedWords, RunSnapshot, SaveCut, SavedStart, Stored, StoredArea, UnnamedParts, WriteStage,
    blank_maps,
};
use scenes::arrival::state::{ArrivalStage, ArrivalState, StatusBarWait};
use scenes::arrival::{
    ArrivalReport, ArrivalScene, LoadingNews, Rules, SavedArrival, SavedArrivalBegun, Start,
};
use scenes::menu::FrameEnd;
use scenes::options::{self, OptionsItem, OptionsStage, OptionsState, WayOut};
use serde::Deserialize;
use types::options::{FileBegins, Language, Settings, SpecialSetting};
use types::save_files::{Binding, Control, OpaqueValue, default_controls};
use types::supplies::{Ammo, ReserveMode, Selectable, Stock};
use types::{
    Area, ControllerButton, Pair, PlayFrames, PlayHours, PlayMinutes, PlaySeconds, PlayTime, Set,
    StationId,
};

const SAVED_ENTRY: &str = "ASavedArrivalBegins";
const SAVED_REPORT_KEY: &str = "report";

#[derive(Deserialize)]
struct VectorFile {
    vector: Vec<toml::Table>,
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Source {
    Constructed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SavedVector {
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
    live: Option<LiveRow>,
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
    battery: Option<Vec<u8>>,
    completion: Option<CompletionRow>,
    cuts: Vec<CutRow>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct LocationRow {
    area: Area,
    station: StationId,
}

impl LocationRow {
    const fn restart(self) -> RestartPoint {
        RestartPoint {
            destination: Destination::CeresArrival,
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

#[derive(Deserialize, Clone)]
#[serde(deny_unknown_fields)]
struct ProgressRow {
    item_count: u16,
    remembered_area: Area,
    remembered_cells: Vec<u8>,
}

#[derive(Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct LiveRow {
    frame: u32,
    random: u32,
    slot: String,
    video_marker: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CarriedRow {
    frame: u32,
    random: u32,
    slot: String,
    video_marker: u32,
    retained_word: Option<u16>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PendingRow {
    owner: Mode,
    admission: Admission,
    first_work: FirstWork,
    restart: LocationRow,
    stored_settings: SettingsRow,
    final_settings: SettingsRow,
    profile: ProfileRow,
    live: LiveRow,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum OptionsStageRow {
    Leaving,
}

#[derive(Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct OptionsRow {
    stage: OptionsStageRow,
    level: Level,
    moonwalk: SpecialSetting,
}

#[derive(Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct CartridgeRow {
    active: String,
    image: Vec<u8>,
    pending_write: Held,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(from = "bool")]
enum Held {
    Nothing,
    Held,
}

impl From<bool> for Held {
    fn from(held: bool) -> Self {
        if held { Self::Held } else { Self::Nothing }
    }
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

#[derive(Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct PriorRow {
    options: OptionsRow,
    cartridge: CartridgeRow,
    clock: u32,
    video_marker: u32,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum ScreenRow {
    Blanked,
    Shown,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum BarRow {
    NotBegun,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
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

#[derive(Deserialize, Clone, Copy)]
#[serde(deny_unknown_fields)]
struct CompletionInput {
    cut: u32,
    full_light: Light,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct RoomHandOnRow {
    cut: u32,
    owner: Mode,
    admission: Admission,
    first_work: FirstWork,
    room: NamedStart,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompletionRow {
    handons: Vec<RoomHandOnRow>,
    first_room_work: Vec<u32>,
    requests: Vec<SaveCut>,
    receipts: Vec<WriteStage>,
    pending_write: Held,
    battery: Vec<u8>,
    work_count: u32,
    battery_writes: u32,
}

#[derive(Deserialize, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
struct CutRow {
    cut: u32,
    owner: Mode,
    pending: Held,
    work_count: u32,
    battery_writes: u32,
}

// TOML holds no `None` inside an enum, so the invented profile has a weapon selected and
// its pending entry restores through the vector's own format.
const NO_STOCK: Stock = Stock {
    count: 0,
    capacity: 0,
};
const UNSET_WORD: Binding = Binding::Unrecognized(OpaqueValue::Word(0));
const STATION_START_LOCATION: LocationRow = LocationRow {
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
const HER_SPRITE_SET: u8 = 4;
const LAST_LEVEL_BEFORE_FULL: u8 = 14;
const REPORT_CUT: u32 = 0;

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
        directions: EnumMap::from_fn(|_| UNSET_WORD),
        settings: stored,
        energy: NO_STOCK,
        reserves: NO_STOCK,
        reserve_mode: Stored::Known(ReserveMode::NoTank),
        spare_supply_word: 0,
        ammunition: EnumMap::from_fn(|_: Ammo| NO_STOCK),
        weapon: Stored::Known(Some(Selectable::GrappleBeam)),
        play_time: NO_PLAY_TIME,
        placement_disabled: 0,
        startup_word: 0,
        retained: RetainedWords(Vec::new()),
    }
}

fn play_time((hours, minutes, seconds, frames): PlayTimeRow) -> PlayTime {
    PlayTime {
        hours,
        minutes,
        seconds,
        frames,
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
    if let Some(time) = row.play_time {
        profile.play_time = play_time(time);
    }
    if let Some(word) = row.retained_word {
        profile.retained = RetainedWords(Vec::from([word]));
    }
}

fn progress(row: Option<&ProgressRow>) -> (Progress, save_files::RememberedMaps) {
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

fn destination(selected: FileBegins) -> Destination {
    match selected {
        FileBegins::Intro => Destination::Intro,
        FileBegins::Escape => Destination::ZebesFlight,
        FileBegins::CeresArrival => Destination::CeresArrival,
        FileBegins::InPlay => Destination::InPlay,
    }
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
    let mut restart = vector
        .saved_location
        .unwrap_or(STATION_START_LOCATION)
        .restart();
    restart.destination = destination(vector.selected);
    SavedStart {
        run: Box::new(RunSnapshot {
            profile,
            progress,
            maps,
            restart,
            tail: RetainedWords(Vec::new()),
        }),
        settings: vector
            .final_settings
            .map_or_else(Settings::default, SettingsRow::settings),
    }
}

fn station_content() -> Start {
    Start {
        place: STATION_PLACE,
        view: STATION_VIEW,
        station: STATION_START_LOCATION.station,
        own: RowColours([Colour::BLACK; ROW_COLOURS]),
    }
}

fn station_goal() -> Palette {
    Palette([Colour::BLACK; PALETTE_SLOTS])
}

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

fn options_before_the_report(vector: &SavedVector) -> OptionsState {
    let begins = vector.report.file_begins().expect("a report into the game");
    let (level, settings) = vector.prior.as_ref().map_or_else(
        || {
            let settings = vector
                .final_settings
                .map_or_else(Settings::default, SettingsRow::settings);
            (Level::new(1).unwrap(), settings)
        },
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
        panic!("options left its leave: {:?}", state.stage);
    };
    OptionsRow {
        stage: OptionsStageRow::Leaving,
        level: state.screen.level(),
        moonwalk: state.settings.moonwalk,
    }
}

struct Beside {
    live: Option<LiveRow>,
    cartridge: Option<CartridgeRow>,
    battery: Option<Vec<u8>>,
    clock: Option<u32>,
    video_marker: Option<u32>,
}

struct World {
    owner: Mode,
    options: OptionsState,
    admitted: Option<HandOn<SavedArrival>>,
    pending: Option<HandOn<SavedArrival>>,
    begun: Option<SavedArrivalBegun>,
    arrival: Option<ArrivalState>,
    work_count: u32,
    save_requests: Vec<SaveCut>,
    save_receipts: Vec<WriteStage>,
    rooms: Option<(u32, HandOn<RoomEntry<RoomLoadRequest>>)>,
    room_work: Vec<u32>,
    beside: Beside,
}

impl World {
    fn new(vector: &SavedVector) -> Self {
        Self {
            owner: Mode::Options,
            options: options_before_the_report(vector),
            admitted: None,
            pending: None,
            begun: None,
            arrival: None,
            work_count: 0,
            save_requests: Vec::new(),
            save_receipts: Vec::new(),
            rooms: None,
            room_work: Vec::new(),
            beside: Beside {
                live: vector.live.clone(),
                cartridge: vector.prior.as_ref().map(|prior| prior.cartridge.clone()),
                battery: vector.battery.clone(),
                clock: vector.prior.as_ref().map(|prior| prior.clock),
                video_marker: vector.prior.as_ref().map(|prior| prior.video_marker),
            },
        }
    }

    fn battery_writes(&self) -> u32 {
        self.save_receipts
            .iter()
            .filter(|&&stage| stage == WriteStage::ChecksWritten)
            .count()
            .try_into()
            .unwrap()
    }

    fn report_cut(&mut self, vector: &SavedVector) {
        let mut options = self.options;
        let one_frame = FrameEnd::OneFinished(Set::default());
        let begins = vector.report.file_begins().unwrap();
        options::step(&mut options, one_frame, begins).expect("a frame of the leave");
        assert_eq!(
            options.stage,
            OptionsStage::HandedOn(vector.report),
            "{}: the report",
            vector.id
        );
        let Ok(released) =
            SavedArrival::released(vector.report, saved_start(vector), options.screen)
        else {
            return;
        };
        let routed = hand_on(Mode::Options, file_start_end(begins), released)
            .expect("Options hands on its saved file");
        self.options = options;
        self.owner = routed.owner;
        match routed.opportunity.admission {
            Admission::ReportCut => self.pending = Some(routed),
            Admission::FollowingCut => self.admitted = Some(routed),
        }
    }

    fn arrival_cut(&mut self, cut: u32, inputs: Option<CompletionInput>) {
        if let Some(admitted) = self.admitted.take() {
            self.pending = Some(admitted);
        }
        if let Some(routed) = self.pending.take() {
            let begun = routed.entry.begin(&station_content(), station_goal());
            self.arrival = Some(begun.state);
            self.begun = Some(begun);
            self.work_count = self.work_count.checked_add(1).unwrap();
            return;
        }
        let Some(state) = self.arrival.as_mut() else {
            return;
        };
        if let Some(input) = inputs
            && input.cut == cut
            && state.stage == ArrivalStage::Preparing
        {
            *state = ArrivalState {
                stage: ArrivalStage::FadingIn,
                brightness: ScreenLight::Lit(Level::new(LAST_LEVEL_BEFORE_FULL).unwrap()),
                count: Rules::REFERENCE.rhythm,
                status_bar: StatusBarWait::Up,
            };
        }
        let report = arrival_frame(state);
        if let Some(input) = inputs {
            assert_eq!(
                Light::of(report.brightness),
                input.full_light,
                "cut {cut}: full light"
            );
        }
        if report.play_begins() {
            let room = self.begun.as_ref().unwrap().station.load;
            let routed = hand_on(Mode::Arrival, ModeEnd::ArrivalFinished, RoomEntry { room })
                .expect("the arrival hands on its room");
            self.owner = routed.owner;
            self.rooms = Some((cut, routed));
        }
    }

    fn rooms_cut(&mut self, cut: u32, inputs: Option<CompletionInput>) {
        let Some((report_cut, routed)) = self.rooms.as_ref() else {
            return;
        };
        if cut == first_work_cut(routed.opportunity.first_work, *report_cut) {
            self.room_work.push(cut);
        }
        if let Some(input) = inputs {
            let light = self.arrival.unwrap().brightness;
            assert_eq!(Light::of(light), input.full_light, "cut {cut}: full light");
        }
    }

    fn cut(&mut self, vector: &SavedVector, cut: u32) {
        let inputs = vector
            .completion_inputs
            .iter()
            .flatten()
            .copied()
            .find(|input| input.cut == cut);
        match (cut, self.owner) {
            (REPORT_CUT, Mode::Options) => self.report_cut(vector),
            (_, Mode::Arrival) => self.arrival_cut(cut, inputs),
            (_, Mode::Rooms) => self.rooms_cut(cut, inputs),
            (_, owner) => panic!("{}: no cut of {owner:?} here", vector.id),
        }
    }

    fn restored(&mut self) {
        let Some(routed) = self.pending.take() else {
            return;
        };
        let saved = toml::to_string(&routed.entry).unwrap();
        let entry: SavedArrival = toml::from_str(&saved).unwrap();
        assert_eq!(entry, routed.entry, "the pending entry restores as it is");
        self.pending = Some(HandOn {
            owner: routed.owner,
            opportunity: routed.opportunity,
            entry,
        });
    }

    fn cut_row(&self, cut: u32) -> CutRow {
        CutRow {
            cut,
            owner: self.owner,
            pending: (self.pending.is_some() || self.admitted.is_some()).into(),
            work_count: self.work_count,
            battery_writes: self.battery_writes(),
        }
    }
}

fn arrival_frame(state: &mut ArrivalState) -> ArrivalReport {
    let content = station_content();
    let suit = SeenColours([Colour::BLACK; SEEN_COLOURS]);
    let sets = owner_sets();
    let scene = ArrivalScene {
        start: &content,
        suit: &suit,
        sets: &sets,
        rules: Rules::REFERENCE,
    };
    scene.step(state, Set::<LoadingNews>::default(), &station_goal())
}

fn following(cut: u32) -> u32 {
    cut.checked_add(1).unwrap()
}

fn first_work_cut(first_work: FirstWork, report_cut: u32) -> u32 {
    match first_work {
        FirstWork::ReportCut => report_cut,
        FirstWork::FollowingCut | FirstWork::NextNewWork => following(report_cut),
    }
}

fn last_cut(vector: &SavedVector) -> u32 {
    let cuts = vector.cuts.iter().map(|row| row.cut);
    let inputs = vector
        .completion_inputs
        .iter()
        .flatten()
        .map(|input| input.cut);
    cuts.chain(inputs).max().unwrap()
}

fn run(vector: &SavedVector) -> World {
    let mut world = World::new(vector);
    for cut in REPORT_CUT..=last_cut(vector) {
        world.cut(vector, cut);
        if let Some(row) = vector.cuts.iter().find(|row| row.cut == cut) {
            assert_eq!(&world.cut_row(cut), row, "{}: cut {cut}", vector.id);
        }
        if vector.restore_after == Some(cut) {
            world.restored();
        }
    }
    world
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

fn check_progress(id: &str, expected: Option<&ProgressRow>, run: &RunSnapshot) {
    let Some(row) = expected else {
        return;
    };
    assert_eq!(run.progress.item_count, row.item_count, "{id}: items");
    let cells = &run.maps[row.remembered_area].as_slice()[..row.remembered_cells.len()];
    assert_eq!(
        cells,
        row.remembered_cells.as_slice(),
        "{id}: remembered map"
    );
    let ceres = &run.maps[Area::Ceres];
    assert!(
        ceres.as_slice().iter().all(|&cell| cell == 0),
        "{id}: Ceres's map"
    );
}

fn check_pending(vector: &SavedVector) {
    let Some(row) = &vector.expected_pending else {
        return;
    };
    let id = &vector.id;
    let mut world = World::new(vector);
    world.report_cut(vector);
    let routed = world
        .pending
        .as_ref()
        .or(world.admitted.as_ref())
        .expect("a pending entry");
    assert_eq!(routed.owner, row.owner, "{id}: owner");
    assert_eq!(
        routed.opportunity.admission, row.admission,
        "{id}: admission"
    );
    assert_eq!(
        routed.opportunity.first_work, row.first_work,
        "{id}: first work"
    );
    assert_eq!(
        routed.entry.light,
        ScreenLight::BLACK,
        "{id}: the blank screen kept"
    );
    let start = &routed.entry.start;
    assert_eq!(start.run.restart, row.restart.restart(), "{id}: restart");
    check_settings(
        id,
        "stored settings",
        Some(row.stored_settings),
        start.run.profile.settings,
    );
    check_settings(
        id,
        "final settings",
        Some(row.final_settings),
        start.settings,
    );
    check_profile(id, Some(row.profile), &start.run.profile);
    assert_eq!(world.beside.live.as_ref(), Some(&row.live), "{id}: live");
}

fn check_refused(vector: &SavedVector, world: &World) {
    let Some(row) = &vector.expected_refused else {
        return;
    };
    let id = &vector.id;
    assert_eq!(options_row(world.options), row.options, "{id}: options");
    assert_eq!(
        world.beside.cartridge.as_ref(),
        Some(&row.cartridge),
        "{id}: cartridge"
    );
    assert_eq!(world.beside.clock, Some(row.clock), "{id}: clock");
    assert_eq!(
        world.beside.video_marker,
        Some(row.video_marker),
        "{id}: video"
    );
}

const fn screen(row: ScreenRow, level: Level) -> ScreenLight {
    match row {
        ScreenRow::Blanked => ScreenLight::Blank(level),
        ScreenRow::Shown => ScreenLight::Lit(level),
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
    assert_eq!(
        begun.station.load,
        RoomLoadRequest::Named(row.start),
        "{id}: request"
    );
    assert_eq!(begun.countdown, row.countdown, "{id}: countdown");
    let PictureRow::GameplayPreparation = row.picture;
    assert!(
        matches!(begun.state.brightness, ScreenLight::Blank(_)),
        "{id}: picture blank"
    );
    let content = station_content();
    assert_eq!(begun.start.place, content.place, "{id}: her place");
    assert_eq!(
        begun.start.prior_centre, content.place,
        "{id}: her prior centre"
    );
    assert_eq!(
        begun.start.remembered, content.place,
        "{id}: remembered place"
    );
    assert_eq!(begun.start.view, content.view, "{id}: view");
    assert_eq!(begun.start.facing, types::Facing::Screen, "{id}: facing");
}

fn check_installed(vector: &SavedVector, world: &World) {
    let id = &vector.id;
    let Some(begun) = &world.begun else {
        assert!(
            vector.begin.is_none() && vector.installed_settings.is_none(),
            "{id}: no start"
        );
        return;
    };
    check_begin(vector, begun);
    let run = &begun.run.run;
    if let Some(location) = vector.retained_restart {
        assert_eq!(
            run.restart,
            location.restart(),
            "{id}: the retained restart point"
        );
    }
    check_settings(
        id,
        "installed settings",
        vector.installed_settings,
        begun.run.settings,
    );
    check_profile(id, vector.installed_profile, &run.profile);
    check_progress(id, vector.installed_progress.as_ref(), run);
    if let Some(carried) = &vector.carried {
        let live = world.beside.live.as_ref().expect("live values");
        let beside = (
            carried.frame,
            carried.random,
            carried.slot.as_str(),
            carried.video_marker,
        );
        assert_eq!(
            beside,
            (
                live.frame,
                live.random,
                live.slot.as_str(),
                live.video_marker
            ),
            "{id}"
        );
        if let Some(word) = carried.retained_word {
            assert_eq!(run.profile.retained.0, [word], "{id}: retained word");
        }
    }
    let unchanged = saved_start(vector);
    assert_eq!(
        begun.run, unchanged,
        "{id}: the whole selected run is carried"
    );
}

fn check_completion(vector: &SavedVector, world: &World) {
    let Some(row) = &vector.completion else {
        return;
    };
    let id = &vector.id;
    let handons: Vec<RoomHandOnRow> = world
        .rooms
        .iter()
        .map(|(cut, routed)| RoomHandOnRow {
            cut: *cut,
            owner: routed.owner,
            admission: routed.opportunity.admission,
            first_work: routed.opportunity.first_work,
            room: match routed.entry.room {
                RoomLoadRequest::Named(start) => start,
                RoomLoadRequest::Into { .. } => panic!("{id}: a named room"),
            },
        })
        .collect();
    assert_eq!(handons, row.handons, "{id}: hand-ons");
    assert_eq!(world.room_work, row.first_room_work, "{id}: room work");
    assert_eq!(world.save_requests, row.requests, "{id}: save requests");
    assert_eq!(world.save_receipts, row.receipts, "{id}: save receipts");
    assert_eq!(row.pending_write, Held::Nothing, "{id}: no write pending");
    assert_eq!(
        world.beside.battery.as_ref(),
        Some(&row.battery),
        "{id}: battery"
    );
    assert_eq!(world.work_count, row.work_count, "{id}: work count");
    assert_eq!(
        world.battery_writes(),
        row.battery_writes,
        "{id}: battery writes"
    );
}

fn saved_vectors() -> Vec<SavedVector> {
    let text = vector_file::read("screens-arrival").unwrap();
    toml::from_str::<VectorFile>(&text)
        .unwrap()
        .vector
        .into_iter()
        .filter(|table| table.contains_key(SAVED_REPORT_KEY))
        .map(|table| toml::Value::Table(table).try_into().unwrap())
        .collect()
}

#[test]
fn every_saved_arrival_vector_passes() {
    let vectors = saved_vectors();
    assert!(!vectors.is_empty());
    for vector in &vectors {
        assert_eq!(vector.entries, [SAVED_ENTRY], "{}", vector.id);
        check_pending(vector);
        let world = run(vector);
        check_refused(vector, &world);
        check_installed(vector, &world);
        check_completion(vector, &world);
    }
}

#[test]
fn a_restored_pending_entry_begins_as_the_kept_one() {
    for vector in saved_vectors() {
        let Some(after) = vector.restore_after else {
            continue;
        };
        let kept = run(&SavedVector {
            restore_after: None,
            ..toml::Value::Table(find_table(&vector.id))
                .try_into()
                .unwrap()
        });
        let restored = run(&vector);
        assert_eq!(
            kept.begun, restored.begun,
            "{}: restored after cut {after}",
            vector.id
        );
    }
}

fn find_table(id: &str) -> toml::Table {
    let text = vector_file::read("screens-arrival").unwrap();
    toml::from_str::<VectorFile>(&text)
        .unwrap()
        .vector
        .into_iter()
        .find(|table| table["id"].as_str() == Some(id))
        .unwrap()
}
