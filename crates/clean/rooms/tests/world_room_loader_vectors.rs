#![cfg(test)]

use core::num::{NonZeroUsize, Wrapping};
use std::collections::BTreeMap;

use boss_ceres_ridley::Clearing;
use camera::Heights;
use render::{Colour, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};
use rooms::doors::{DoorRule, RoomCall};
use rooms::intro_rooms::state::{CollisionGrid, DemoPad, GridSize, IntroActor, RoomStart};
use rooms::landing_load::{Bytes, LoadPhase, Upload, UploadContent, UploadDestination};
use rooms::loader::{
    ActorFamilies, ActorPlacement, ActorSlot, BeamColours, Belonging, ColourInRow,
    ConditionalVersion, DoorwayPlan, Entrance, FlashbackRooms, HerColours, IntroRoom, LoadCue,
    LoadKind, LoadWorld, LoaderContent, OwnColours, PlayRoom, RoomId, RoomLoadEvent, RoomLoadState,
    RoomLoadStep, RoomPlan, Species, SpeciesRow, SpriteRow, SuitRows, Tileset, TilesetId,
    VersionPlan, VersionSetup, script,
};
use rooms::shaft_entry::door::ShaftVersion;
use rooms::shaft_entry::state::ScreenMode;
use rooms::shaft_entry::view::SHAFT_ENTRY_VIEW;
use rooms::{RoomLoadProgress, RoomLoadRequest};
use serde::Deserialize;
use session::progress::{Condition, Progress, Version};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use tilemap::{
    Place, Placement, Places, RoomCells, RoomContent, SCREEN_COUNT, Screens, ScreensAtStart,
    ScreensSize, SlopeShapes,
};
use types::program::{At, Step};
use types::room_cell::{CellKind, Mark, RoomCell, StandInWay};
use types::{Area, Beam, Cell, DoorwayId, Event, Item, Look, Pair, Picture, ScreenKind, set_of};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    vector: Vec<Vector>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Vector {
    id: String,
    source: String,
    entries: Vec<String>,
    before: Before,
    after: After,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
enum KindName {
    Passage,
    Start,
    Flashback,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    kind: KindName,
    doorway: Option<String>,
    room: Option<String>,
    entrance: Option<String>,
    flashback: Option<RoomStart>,
    events: Option<Vec<String>>,
    suit: Option<Vec<Item>>,
    calls: Option<Vec<String>>,
    preface: Option<String>,
    reached: Option<Reached>,
    restores: Option<bool>,
    then: Option<Then>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Then {
    reached: Reached,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(untagged)]
enum Reached {
    Word(RoomLoadProgress),
    Gone { gone: NonZeroUsize },
}

impl Reached {
    const fn progress(self) -> RoomLoadProgress {
        match self {
            Self::Word(progress) => progress,
            Self::Gone { gone } => RoomLoadProgress::Gone(gone),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    version: Option<String>,
    done: Option<Vec<String>>,
    let_go: Option<Vec<Belonging>>,
    view_affine: Option<bool>,
    cells: Option<String>,
    screens: Option<ScreensRecord>,
    screens_after_own: Option<ScreenKind>,
    camera: Option<CameraRecord>,
    placements: Option<Vec<(String, [u16; 2])>>,
    rule_ran: Option<bool>,
    sealed: Option<Vec<[u16; 2]>>,
    kind_at: Option<KindAt>,
    cap_placed: Option<bool>,
    map: Option<MapRecord>,
    actors: Option<ActorsRecord>,
    random: Option<u16>,
    goal_rows: Option<Rows>,
    screen_rows: Option<Rows>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ScreensRecord {
    Named(String),
    Table { table: String },
    Own { own: Vec<ScreenKind>, rest: String },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraRecord {
    size: [usize; 2],
    heights: [u16; 2],
    built: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindAt {
    cell: [u16; 2],
    kind: CellKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapRecord {
    cell: [i32; 2],
    blocks: [u16; 2],
    area: Area,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActorsRecord {
    gone: Option<Vec<usize>>,
    graphics: Option<bool>,
    placed: Option<Vec<(String, usize)>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Rows {
    Named(String),
    Listed(BTreeMap<String, RowRecord>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RowRecord {
    One(String),
    Layers(Vec<String>),
}

const OLD: &str = "Old";
const OLD_COLOUR: u16 = 0x7FFF;
const NAMED_ROWS: [&str; 28] = [
    "Steel0",
    "Steel1",
    "Steel2",
    "Steel3",
    "Steel4",
    "Steel5",
    "Steel6",
    "Steel7",
    "Rust0",
    "Rust1",
    "Rust2",
    "Rust3",
    "Rust4",
    "Rust5",
    "Rust6",
    "Rust7",
    "WaveBeam",
    "PowerSuit",
    "VariaSuit",
    "GravitySuit",
    "Flash",
    "Common",
    "DroneColours",
    "VentColours",
    "HatchColours",
    "VentGlow",
    "Unused0",
    "Unused1",
];
const GLOW: &str = "VentGlow";
const GLOW_FROM: u8 = 1;
const GLOW_LENGTH: usize = 3;

fn row(name: &str) -> RowColours {
    let index = NAMED_ROWS
        .iter()
        .position(|&named| named == name)
        .unwrap_or_else(|| panic!("unknown colour row {name}"));
    let base = index.strict_add(1).strict_mul(ROW_COLOURS);
    RowColours(core::array::from_fn(|i| {
        Colour::new(u16::try_from(base.strict_add(i)).unwrap()).unwrap()
    }))
}

fn rows(prefix: &str) -> [RowColours; 8] {
    core::array::from_fn(|i| row(&format!("{prefix}{i}")))
}

fn layered(layers: &[String]) -> [Colour; ROW_COLOURS] {
    let mut colours = [Colour::new(OLD_COLOUR).unwrap(); ROW_COLOURS];
    for (order, name) in layers.iter().enumerate() {
        let from = if name == GLOW {
            usize::from(GLOW_FROM)
        } else {
            0
        };
        let length = if name == GLOW {
            GLOW_LENGTH
        } else {
            ROW_COLOURS
        };
        assert!(
            order == 0 || from != 0,
            "a layer from colour 0 hides the rest"
        );
        let source = row(name).0;
        colours[from..from.strict_add(length)].copy_from_slice(&source[..length]);
    }
    colours
}

const COLUMNS: u8 = 32;
const ROWS: u16 = 16;
const DOOR_COLUMN: u16 = 31;
const DOOR_TOP: u16 = 8;
const SEALED_BELOW: [u16; 3] = [9, 10, 11];
const CELL_SETS: [(&str, u16); 4] = [
    ("Old", 100),
    ("CalmCells", 101),
    ("BackCells", 102),
    ("AlarmedCells", 103),
];

fn picture_of(name: &str) -> u16 {
    CELL_SETS
        .iter()
        .find(|(named, _)| *named == name)
        .unwrap_or_else(|| panic!("unknown cells {name}"))
        .1
}

fn cells(name: &str) -> RoomCells {
    let picture = Picture::new(picture_of(name)).unwrap();
    let cells = (0..ROWS)
        .flat_map(|y| (0..u16::from(COLUMNS)).map(move |x| Pair { x, y }))
        .map(|at| RoomCell {
            kind: if at.x == DOOR_COLUMN && SEALED_BELOW.contains(&at.y) {
                CellKind::Solid
            } else {
                CellKind::Air
            },
            mark: Mark::Number(0),
            look: Look::unflipped(picture),
        })
        .collect();
    RoomCells::new(COLUMNS, cells).unwrap()
}

const HALL: RoomId = RoomId(1);
const FROM_SHAFT: DoorwayId = DoorwayId(1);
const FROM_VAULT: DoorwayId = DoorwayId(2);
const STEEL: TilesetId = TilesetId(1);
const RUST: TilesetId = TilesetId(2);
const DRONE: Species = Species(1);
const VENT: Species = Species(2);
const HATCH: Species = Species(3);
const ALARM: Event = Event::TimeBombSet;
const FLOOD: Event = Event::AcidReceded;
const VERSIONS: [&str; 3] = ["Alarmed", "Back", "Flooded"];
const USUAL: &str = "Calm";

fn doorway(name: &str) -> DoorwayId {
    match name {
        "FromShaft" => FROM_SHAFT,
        "FromVault" => FROM_VAULT,
        other => panic!("unknown doorway {other}"),
    }
}

fn event(name: &str) -> Event {
    match name {
        "Alarm" => ALARM,
        "Flood" => FLOOD,
        other => panic!("unknown event {other}"),
    }
}

fn species_name(species: Species) -> &'static str {
    [(DRONE, "Drone"), (VENT, "Vent"), (HATCH, "Hatch")]
        .iter()
        .find(|(listed, _)| *listed == species)
        .unwrap()
        .1
}

fn sprite_row(row: u8) -> SpriteRow {
    SpriteRow::new(row).unwrap()
}

const fn actor(species: Species) -> ActorPlacement {
    ActorPlacement {
        species,
        place: Pair {
            x: Wrapping(64),
            y: Wrapping(64),
        },
    }
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

fn hall_size() -> ScreensSize {
    ScreensSize::new(2, 1).unwrap()
}

fn alarm_screens() -> [ScreenKind; SCREEN_COUNT] {
    core::array::from_fn(|i| {
        if i % 3 == 0 {
            ScreenKind::Closed
        } else {
            ScreenKind::Open
        }
    })
}

fn calm(cells_name: &str) -> VersionPlan {
    VersionPlan {
        cells: cells(cells_name),
        terrain: Vec::new(),
        blocks: no_blocks(),
        screens: ScreensAtStart::Preset {
            size: hall_size(),
            own: vec![ScreenKind::Open, ScreenKind::Closed],
        },
        placements: Vec::new(),
        tileset: STEEL,
        species: vec![SpeciesRow {
            species: DRONE,
            row: sprite_row(1),
        }],
        actors: vec![actor(DRONE)],
        setup: VersionSetup::Nothing,
    }
}

const fn no_blocks() -> RoomContent {
    RoomContent {
        reactions: BTreeMap::new(),
        doors: Vec::new(),
    }
}

fn hall() -> RoomPlan {
    let alarmed = VersionPlan {
        cells: cells("AlarmedCells"),
        screens: ScreensAtStart::Table {
            size: hall_size(),
            kinds: alarm_screens(),
        },
        placements: vec![
            Placement::Scroll {
                cell: cell([3, 4]),
                changes: Vec::new(),
            },
            Placement::StandIn {
                cell: cell([DOOR_COLUMN, DOOR_TOP]),
                way: StandInWay::Across,
                reach: -1,
            },
        ],
        tileset: RUST,
        species: vec![
            SpeciesRow {
                species: DRONE,
                row: sprite_row(1),
            },
            SpeciesRow {
                species: VENT,
                row: sprite_row(3),
            },
        ],
        actors: vec![actor(DRONE), actor(VENT), actor(VENT)],
        setup: VersionSetup::Shaft {
            version: ShaftVersion::Escape,
            door_top: cell([DOOR_COLUMN, DOOR_TOP]),
        },
        ..calm("AlarmedCells")
    };
    let flooded = VersionPlan {
        species: vec![
            SpeciesRow {
                species: VENT,
                row: sprite_row(3),
            },
            SpeciesRow {
                species: HATCH,
                row: sprite_row(3),
            },
            SpeciesRow {
                species: DRONE,
                row: sprite_row(4),
            },
        ],
        actors: vec![actor(VENT), actor(HATCH), actor(DRONE)],
        ..calm("CalmCells")
    };
    RoomPlan {
        area: Area::Ceres,
        map_place: Pair { x: 3, y: 4 },
        size: hall_size(),
        heights: heights([40, 64]),
        versions: vec![
            ConditionalVersion {
                condition: Condition::Happened(ALARM),
                plan: alarmed,
            },
            ConditionalVersion {
                condition: Condition::EnteredBy(FROM_VAULT),
                plan: calm("BackCells"),
            },
            ConditionalVersion {
                condition: Condition::Happened(FLOOD),
                plan: flooded,
            },
        ],
        usual: calm("CalmCells"),
    }
}

const fn heights([while_not_rising, while_rising]: [u16; 2]) -> Heights {
    Heights {
        while_not_rising: Wrapping(while_not_rising),
        while_rising: Wrapping(while_rising),
    }
}

fn intro_grid(picture: u16, mark: u8) -> CollisionGrid {
    CollisionGrid {
        size: GridSize {
            columns: 2,
            rows: 2,
        },
        cells: (0..4)
            .map(|_| RoomCell {
                kind: CellKind::Solid,
                mark: Mark::Number(mark),
                look: Look::unflipped(Picture::new(picture).unwrap()),
            })
            .collect(),
    }
}

const FIGHT_PICTURE: u16 = 200;
const DISCOVERY_PICTURE: u16 = 201;
const INTRO_OLD_PICTURE: u16 = 99;

fn content() -> LoaderContent {
    LoaderContent {
        rooms: BTreeMap::from([(HALL, hall())]),
        doorways: BTreeMap::from([
            (
                FROM_SHAFT,
                DoorwayPlan {
                    room: HALL,
                    rule: DoorRule::FromCeresElevatorShaft,
                    items_dark: false,
                },
            ),
            (
                FROM_VAULT,
                DoorwayPlan {
                    room: HALL,
                    rule: DoorRule::Nothing,
                    items_dark: false,
                },
            ),
        ]),
        tilesets: BTreeMap::from([
            (
                STEEL,
                Tileset {
                    rows: rows("Steel"),
                },
            ),
            (RUST, Tileset { rows: rows("Rust") }),
        ]),
        species: BTreeMap::from([
            (DRONE, row("DroneColours")),
            (VENT, row("VentColours")),
            (HATCH, row("HatchColours")),
        ]),
        her: HerColours {
            beams: vec![BeamColours {
                switched_on: set_of([Beam::Wave]),
                row: row("WaveBeam"),
            }],
            suits: SuitRows {
                power: row("PowerSuit"),
                varia: row("VariaSuit"),
                gravity: row("GravitySuit"),
            },
            flashing: row("Flash"),
            common: row("Common"),
        },
        slope_shapes: SlopeShapes(BTreeMap::new()),
        flashbacks: FlashbackRooms {
            fight: intro_grid(FIGHT_PICTURE, 0),
            discovery: intro_grid(DISCOVERY_PICTURE, 0),
        },
    }
}

const OLD_ACTORS: [usize; 2] = [0, 1];
const FIRST_RANDOM: u16 = 19;

struct Families {
    standing: Vec<usize>,
    gone: Vec<usize>,
    placed: Vec<(Species, usize)>,
    random: RandomSequence,
}

impl ActorFamilies for Families {
    fn leave(&mut self, clearing: Clearing) {
        let count = match clearing {
            Clearing::Whole => self.standing.len(),
            Clearing::Leave(count) => count.min(self.standing.len()),
        };
        self.gone.extend(self.standing.drain(..count));
    }

    fn place(&mut self, actor: &ActorPlacement, slot: ActorSlot) -> Option<OwnColours> {
        self.placed.push((actor.species, slot.0));
        (actor.species == VENT).then(|| {
            advance_random(&mut self.random);
            OwnColours {
                from: ColourInRow::new(GLOW_FROM).unwrap(),
                colours: row(GLOW).0[..GLOW_LENGTH].to_vec(),
            }
        })
    }
}

fn old_palette() -> Palette {
    Palette([Colour::new(OLD_COLOUR).unwrap(); PALETTE_SLOTS])
}

fn play_room() -> PlayRoom {
    let mut places = Places::default();
    places.0[0] = Place::OtherPart;
    places.0[1] = Place::OtherPart;
    PlayRoom {
        blocks: tilemap::State {
            cells: cells(OLD),
            places,
            screens: Screens {
                size: ScreensSize::new(1, 1).unwrap(),
                kinds: [ScreenKind::Short; SCREEN_COUNT],
            },
        },
        blocks_content: no_blocks(),
        door_cells: Vec::new(),
        palettes: Palettes {
            current: old_palette(),
            target: old_palette(),
        },
        view: SHAFT_ENTRY_VIEW,
        camera: camera::Room::new(
            vec![ScreenKind::Short; SCREEN_COUNT],
            Pair { x: 1, y: 1 },
            heights([0, 0]),
        )
        .unwrap(),
        map: hud::Room {
            cell: Pair { x: 0, y: 0 },
            blocks: Pair { x: 16, y: 16 },
        },
        area: Area::Crateria,
    }
}

fn intro_room() -> IntroRoom {
    IntroRoom {
        grid: intro_grid(INTRO_OLD_PICTURE, 1),
        her: IntroActor {
            centre: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            previous: Pair {
                x: Wrapping(0),
                y: Wrapping(0),
            },
            selection: None,
            pad: DemoPad::NEUTRAL,
        },
    }
}

fn run_of(before: &Before) -> Progress {
    let mut run = Progress::default();
    run.inventory.beams_switched_on = set_of([Beam::Wave]);
    for item in before.suit.iter().flatten() {
        run.inventory.items_switched_on[*item] = true;
    }
    for name in before.events.iter().flatten() {
        run.events[event(name)] = true;
    }
    run
}

fn room_call(name: &str, held: DoorwayId) -> RoomCall {
    match name {
        "LeaveRoom" => RoomCall::LeaveRoom,
        "DrawTopRow" => RoomCall::DrawTopRow,
        "BuildRoom" => RoomCall::BuildRoom(held),
        "FetchTiles" => RoomCall::FetchTiles,
        "FetchContents" => RoomCall::FetchContents,
        "AnimateTiles" => RoomCall::AnimateTiles,
        "PlayMusic" => RoomCall::PlayMusic,
        "ReadLiquid" => RoomCall::ReadLiquid,
        other => panic!("unknown call {other}"),
    }
}

const SPRITES_UPLOAD: Upload = Upload {
    content: UploadContent::SpriteGraphics,
    destination: UploadDestination::SpritePage,
    length: Bytes(16),
    accepted: Bytes(0),
};

fn preface(name: &str) -> LoadPhase {
    match name {
        "Pending" => LoadPhase::Pending,
        "Sprites" => LoadPhase::Sprites(SPRITES_UPLOAD),
        "Ready" => LoadPhase::Ready,
        other => panic!("unknown preface {other}"),
    }
}

struct Outcome {
    state: RoomLoadState,
    play: PlayRoom,
    intro: IntroRoom,
    families: Families,
    events: Vec<RoomLoadEvent>,
}

fn kind_of(before: &Before) -> LoadKind {
    match before.kind {
        KindName::Passage => LoadKind::Passage(doorway(before.doorway.as_deref().unwrap())),
        KindName::Start => {
            assert_eq!(before.room.as_deref(), Some("Hall"));
            LoadKind::Start(RoomLoadRequest {
                room: HALL,
                entrance: Entrance::Doorway(doorway(before.entrance.as_deref().unwrap())),
            })
        }
        KindName::Flashback => LoadKind::Flashback(before.flashback.unwrap()),
    }
}

fn cues(before: &Before) -> Vec<LoadCue> {
    match before.kind {
        KindName::Passage => {
            let held = doorway(before.doorway.as_deref().unwrap());
            before
                .calls
                .iter()
                .flatten()
                .map(|name| LoadCue::Call(room_call(name, held)))
                .collect()
        }
        KindName::Start => vec![LoadCue::Preface(preface(
            before.preface.as_deref().unwrap(),
        ))],
        KindName::Flashback => vec![LoadCue::Frame],
    }
}

fn run(vector: &Vector) -> Outcome {
    let before = &vector.before;
    let content = content();
    let progress = run_of(before);
    let mut outcome = Outcome {
        state: RoomLoadState::new(kind_of(before)),
        play: play_room(),
        intro: intro_room(),
        families: Families {
            standing: OLD_ACTORS.to_vec(),
            gone: Vec::new(),
            placed: Vec::new(),
            random: RandomSequence {
                number: RandomNumber(FIRST_RANDOM),
            },
        },
        events: Vec::new(),
    };
    let reached = before
        .reached
        .map_or(RoomLoadProgress::Done, Reached::progress);
    let mut turns: Vec<(LoadCue, RoomLoadProgress)> =
        cues(before).into_iter().map(|cue| (cue, reached)).collect();
    if before.restores == Some(true) {
        let then = before.then.as_ref().expect("a restored load's next report");
        let turns_before = turns.len();
        take_turns(&mut outcome, &turns, &content, &progress, before.kind);
        let saved = toml::to_string(&outcome.state).expect("a saved load");
        outcome.state = toml::from_str(&saved).expect("a restored load");
        turns = vec![(LoadCue::Frame, then.reached.progress())];
        assert!(turns_before > 0);
    } else {
        assert!(before.then.is_none());
    }
    take_turns(&mut outcome, &turns, &content, &progress, before.kind);
    outcome
}

fn take_turns(
    outcome: &mut Outcome,
    turns: &[(LoadCue, RoomLoadProgress)],
    content: &LoaderContent,
    progress: &Progress,
    kind: KindName,
) {
    for &(cue, reached) in turns {
        let world = match kind {
            KindName::Flashback => LoadWorld::Intro(&mut outcome.intro),
            KindName::Passage | KindName::Start => LoadWorld::Play(&mut outcome.play),
        };
        let events = outcome.state.turn(
            cue,
            world,
            content,
            progress,
            &mut outcome.families,
            reached,
        );
        outcome.events.extend(events);
    }
}

const fn part(step: RoomLoadStep) -> Option<&'static str> {
    match step {
        RoomLoadStep::Await(_) | RoomLoadStep::PlaceHer => None,
        RoomLoadStep::LetGoLines | RoomLoadStep::LetGoRest => Some("RoomLoadLetsGo"),
        RoomLoadStep::ChooseVersion => Some("RoomLoadChoosesVersion"),
        RoomLoadStep::ResetView => Some("RoomLoadResetsView"),
        RoomLoadStep::LayOutCells => Some("RoomLoadLaysOutCells"),
        RoomLoadStep::MapRoom => Some("RoomLoadMapsRoom"),
        RoomLoadStep::FetchTiles => Some("RoomLoadFetchesTiles"),
        RoomLoadStep::AskMusic => Some("RoomLoadAsksMusic"),
        RoomLoadStep::SetUp => Some("RoomLoadSetsUp"),
        RoomLoadStep::LayColours | RoomLoadStep::LaySuitColours => Some("RoomLoadColours"),
        RoomLoadStep::PlaceActors => Some("RoomLoadPlacesActors"),
    }
}

fn done(state: &RoomLoadState) -> Vec<String> {
    let script = script(state.kind);
    let reached = state
        .cursor
        .map_or(script.0.len(), |cursor| match cursor.at {
            At::Before(step) | At::On(step) => step.0,
        });
    let mut parts: BTreeMap<&str, bool> = BTreeMap::new();
    for (index, step) in script.0.iter().enumerate() {
        let Step::Family(step) = step else { continue };
        if let Some(name) = part(*step) {
            *parts.entry(name).or_insert(true) &= index < reached;
        }
    }
    parts
        .into_iter()
        .filter(|&(_, done)| done)
        .map(|(name, _)| name.to_owned())
        .collect()
}

fn version_name(state: &RoomLoadState) -> String {
    match state.version.map(|chosen| chosen.0) {
        Some(Version::Conditional(index)) => VERSIONS[index].to_owned(),
        Some(Version::Default) => USUAL.to_owned(),
        None => "none chosen".to_owned(),
    }
}

fn looks_name(outcome: &Outcome) -> String {
    let intro_picture = outcome.intro.grid.cells[0].look.picture.index();
    let named_intro = [(FIGHT_PICTURE, "Fight"), (DISCOVERY_PICTURE, "Discovery")]
        .iter()
        .find(|(picture, _)| *picture == intro_picture);
    if let Some((_, name)) = named_intro {
        return (*name).to_owned();
    }
    let looks: Vec<u16> = outcome
        .play
        .blocks
        .cells
        .cells()
        .iter()
        .map(|cell| cell.look.picture.index())
        .collect();
    CELL_SETS
        .iter()
        .find(|(_, picture)| looks.iter().all(|look| look == picture))
        .map_or_else(|| format!("{looks:?}"), |(name, _)| (*name).to_owned())
}

fn screens_now(outcome: &Outcome, record: &ScreensRecord) -> (String, String) {
    let screens = &outcome.play.blocks.screens;
    let expected = match record {
        ScreensRecord::Named(name) => {
            assert_eq!(name, OLD);
            Screens {
                size: ScreensSize::new(1, 1).unwrap(),
                kinds: [ScreenKind::Short; SCREEN_COUNT],
            }
        }
        ScreensRecord::Table { table } => {
            assert_eq!(table, "AlarmScreens");
            Screens {
                size: hall_size(),
                kinds: alarm_screens(),
            }
        }
        ScreensRecord::Own { own, rest } => {
            assert_eq!(rest, "Kept");
            let mut kinds = [ScreenKind::Short; SCREEN_COUNT];
            kinds[..own.len()].copy_from_slice(own);
            Screens {
                size: hall_size(),
                kinds,
            }
        }
    };
    (format!("{expected:?}"), format!("{screens:?}"))
}

fn placements_now(outcome: &Outcome) -> Vec<(String, [u16; 2])> {
    let blocks = &outcome.play.blocks;
    let scrolls = blocks.places.0.iter().rev().filter_map(|place| {
        let Place::Scroll(scroll) = place else {
            return None;
        };
        Some(("Scroll".to_owned(), [scroll.cell.x, scroll.cell.y]))
    });
    let stand_ins = (0..blocks.cells.cells().len())
        .filter_map(|count| blocks.cells.cell_at(count))
        .filter(|&at| matches!(blocks.cells.get(at).unwrap().mark, Mark::Reach(_)))
        .map(|at| ("StandIn".to_owned(), [at.x, at.y]));
    scrolls.chain(stand_ins).collect()
}

fn sealed_now(outcome: &Outcome) -> Vec<[u16; 2]> {
    let blocks = &outcome.play.blocks.cells;
    let laid = cells(&looks_name(outcome));
    (0..blocks.cells().len())
        .filter_map(|count| blocks.cell_at(count))
        .filter(|&at| {
            blocks.get(at).unwrap().kind == CellKind::Solid
                && laid.get(at).unwrap().kind != CellKind::Solid
        })
        .map(|at| [at.x, at.y])
        .collect()
}

fn rows_now(palette: &Palette, expected: &Rows) -> Vec<(String, String, String)> {
    let row_of = |number: usize| -> &[Colour] {
        &palette.0[number.strict_mul(ROW_COLOURS)..number.strict_add(1).strict_mul(ROW_COLOURS)]
    };
    let old = layered(&[]);
    match expected {
        Rows::Named(name) => {
            assert_eq!(name, OLD);
            (0..PALETTE_SLOTS / ROW_COLOURS)
                .map(|number| {
                    (
                        format!("r{number}"),
                        format!("{old:?}"),
                        format!("{:?}", row_of(number)),
                    )
                })
                .collect()
        }
        Rows::Listed(rows) => rows
            .iter()
            .map(|(key, record)| {
                let number: usize = key.strip_prefix('r').unwrap().parse().unwrap();
                let wanted = match record {
                    RowRecord::One(name) if name == OLD => old,
                    RowRecord::One(name) => row(name).0,
                    RowRecord::Layers(layers) => layered(layers),
                };
                (
                    key.clone(),
                    format!("{wanted:?}"),
                    format!("{:?}", row_of(number)),
                )
            })
            .collect(),
    }
}

struct Found(Vec<String>);

impl Found {
    fn check(&mut self, field: &str, expected: impl AsRef<str>, actual: impl AsRef<str>) {
        let (expected, actual) = (expected.as_ref(), actual.as_ref());
        if expected != actual {
            self.0
                .push(format!("{field}: expected {expected}, got {actual}"));
        }
    }
}

fn differences(vector: &Vector, outcome: &Outcome) -> Vec<String> {
    let mut found = Found(Vec::new());
    check_progress(&vector.after, outcome, &mut found);
    check_layout(&vector.after, outcome, &mut found);
    check_setup(&vector.after, outcome, &mut found);
    check_actors(&vector.after, outcome, &mut found);
    check_colours(&vector.after, outcome, &mut found);
    found.0
}

fn check_progress(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.play;
    if let Some(version) = &after.version {
        found.check("version", version.clone(), version_name(&outcome.state));
    }
    if let Some(expected) = &after.done {
        found.check(
            "done",
            format!("{expected:?}"),
            format!("{:?}", done(&outcome.state)),
        );
    }
    if let Some(expected) = &after.let_go {
        let gone = outcome.events.iter().filter_map(|event| {
            let RoomLoadEvent::LetGo(belonging) = event else {
                return None;
            };
            Some(*belonging)
        });
        found.check(
            "let_go",
            format!("{:?}", set_of_list(expected.iter().copied())),
            format!("{:?}", set_of_list(gone)),
        );
    }
    if let Some(affine) = after.view_affine {
        found.check(
            "view_affine",
            affine.to_string(),
            play.view.affine.to_string(),
        );
    }
    if let Some(expected) = &after.cells {
        found.check("cells", expected.clone(), looks_name(outcome));
    }
}

fn check_layout(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.play;
    if let Some(record) = &after.screens {
        let (expected, actual) = screens_now(outcome, record);
        found.check("screens", expected, actual);
    }
    if let Some(kind) = after.screens_after_own {
        let own = usize::from(hall_size().across()).strict_mul(usize::from(hall_size().down()));
        let rest = &play.blocks.screens.kinds[own..];
        found.check(
            "screens_after_own",
            format!("{kind:?}"),
            format!(
                "{:?}",
                rest.iter().find(|&&held| held != kind).unwrap_or(&kind)
            ),
        );
    }
    if let Some(camera) = &after.camera {
        let [across, down] = camera.size;
        let expected = camera::Room::new(
            play.blocks.screens.kinds.to_vec(),
            Pair { x: across, y: down },
            heights(camera.heights),
        )
        .unwrap();
        found.check(
            "camera",
            format!("{expected:?}"),
            format!("{:?}", play.camera),
        );
        let built = outcome.events.contains(&RoomLoadEvent::RoomBuilt);
        found.check("camera built", camera.built.to_string(), built.to_string());
    }
}

fn check_setup(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.play;
    if let Some(expected) = &after.placements {
        found.check(
            "placements",
            format!("{expected:?}"),
            format!("{:?}", placements_now(outcome)),
        );
    }
    if let Some(ran) = after.rule_ran {
        found.check(
            "rule_ran",
            ran.to_string(),
            (play.view.mode == ScreenMode::Tiled).to_string(),
        );
    }
    if let Some(sealed) = &after.sealed {
        found.check(
            "sealed",
            format!("{sealed:?}"),
            format!("{:?}", sealed_now(outcome)),
        );
    }
    if let Some(kind_at) = &after.kind_at {
        found.check(
            "kind_at",
            format!("{:?}", Some(kind_at.kind)),
            format!(
                "{:?}",
                play.blocks.cells.get(cell(kind_at.cell)).map(|c| c.kind)
            ),
        );
    }
    if let Some(cap) = after.cap_placed {
        let placed = outcome.events.contains(&RoomLoadEvent::CapBehindHer);
        found.check("cap_placed", cap.to_string(), placed.to_string());
    }
    if let Some(map) = &after.map {
        let [x, y] = map.cell;
        let [across, down] = map.blocks;
        let expected = hud::Room {
            cell: Pair { x, y },
            blocks: Pair { x: across, y: down },
        };
        found.check("map", format!("{expected:?}"), format!("{:?}", play.map));
        found.check(
            "map area",
            format!("{:?}", map.area),
            format!("{:?}", play.area),
        );
    }
}

fn check_actors(after: &After, outcome: &Outcome, found: &mut Found) {
    if let Some(actors) = &after.actors {
        let families = &outcome.families;
        if let Some(gone) = &actors.gone {
            found.check(
                "actors gone",
                format!("{gone:?}"),
                format!("{:?}", families.gone),
            );
        }
        if let Some(graphics) = actors.graphics {
            found.check(
                "actors graphics",
                graphics.to_string(),
                outcome.state.reached.has_graphics().to_string(),
            );
        }
        if let Some(placed) = &actors.placed {
            let actual: Vec<(String, usize)> = families
                .placed
                .iter()
                .map(|&(species, slot)| (species_name(species).to_owned(), slot))
                .collect();
            found.check(
                "actors placed",
                format!("{placed:?}"),
                format!("{actual:?}"),
            );
        }
    }
    if let Some(random) = after.random {
        found.check(
            "random",
            random.to_string(),
            outcome.families.random.number.0.to_string(),
        );
    }
}

fn check_colours(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.play;
    for (name, rows, palette) in [
        ("goal", &after.goal_rows, &play.palettes.target),
        ("screen", &after.screen_rows, &play.palettes.current),
    ] {
        let Some(rows) = rows else { continue };
        for (key, expected, actual) in rows_now(palette, rows) {
            found.check(&format!("{name} {key}"), expected, actual);
        }
    }
}

fn set_of_list(members: impl Iterator<Item = Belonging>) -> types::Set<Belonging> {
    let mut set = types::Set::default();
    for member in members {
        set[member] = true;
    }
    set
}

fn vectors() -> Vec<Vector> {
    let text = vector_file::read("world-room-loader").expect("the vector file");
    toml::from_str::<File>(&text)
        .expect("a vector file the test knows every key of")
        .vector
}

#[test]
fn every_vector_passes() {
    let vectors = vectors();
    assert!(!vectors.is_empty());
    let mut failures = Vec::new();
    for vector in &vectors {
        assert_eq!(vector.source, "constructed", "{}", vector.id);
        assert!(!vector.entries.is_empty(), "{}", vector.id);
        let outcome = run(vector);
        let found = differences(vector, &outcome);
        if !found.is_empty() {
            failures.push(format!("{}: {found:?}", vector.id));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}
