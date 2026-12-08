#![cfg(test)]

use core::num::{NonZeroUsize, Wrapping};
use std::collections::BTreeMap;

use actors::ceres::{CeresEntry, DoorEntry, Stage, VentFacing, VentMount};
use actors::{
    ActorFamily, Clearing, ColourRun, FamiliesAnswer, Population, PopulationEntry, PopulationReply,
    Species,
};
use camera::{Heights, ViewPosition};
use enum_map::EnumMap;
use render::{Colour, ColourInRow, PALETTE_SLOTS, Palette, Palettes, ROW_COLOURS, RowColours};
use render::{PaletteRow, SpriteRow};
use rooms::doors::DoorCell;
use rooms::doors::{Activity, DoorRule, RoomCall};
use rooms::intro_rooms::state::{CollisionGrid, DemoPad, GridSize, IntroActor, RoomStart};
use rooms::landing_load::{Bytes, LoadPhase, Upload, UploadContent, UploadDestination};
use rooms::loader::{
    BeamColours, Belonging, ConditionalVersion, DoorwayPlan, Entrance, FlashbackLoad,
    FlashbackRooms, HerColours, LoadCue, LoadKind, LoadStands, LoadTurn, LoaderContent, NamedPlace,
    PlayRoom, RoomId, RoomLoadEvent, RoomLoadState, RoomLoadStep, RoomPlan, RoomVersion,
    SpeciesRow, StartPlace, StartPlacePlan, SuitRows, Tileset, TilesetId, VersionPlan,
    VersionScreens, VersionSetup, script,
};
use rooms::shaft_entry::door::{RoomSetup, ShaftVersion};
use rooms::shaft_entry::state::{DoorPlacement, RoomView, ScreenLines, ViewSplit};
use rooms::shaft_entry::view::{HUD_LINES, SHAFT_ENTRY_VIEW};
use rooms::{NamedStart, RoomLoadProgress, RoomLoadRefusal, RoomLoadRequest};
use serde::Deserialize;
use session::progress::{Condition, Progress, Version};
use shared_random::{RandomNumber, RandomSequence, advance_random};
use tilemap::{
    DoorExit, DoorLeads, PackedSlope, PackedSlopes, Place, Placement, Places, RoomCells,
    RoomContent, SCREEN_COUNT, Screens, ScreensSize, SlopeShape, SlopeShapes,
};
use types::program::{At, Step};
use types::room_cell::{CellKind, DoorMark, DoorPlace, Mark, RoomCell, ShapeNumber, StandInWay};
use types::{
    Area, Beam, BossKind, Cell, DoorwayId, Flip, Item, Look, Pair, Picture, ScreenKind, Set, Side,
    set_of,
};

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

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum EntranceRecord {
    Doorway(String),
    Place { place: u16 },
}

#[derive(Deserialize, Clone)]
#[serde(untagged)]
enum CallRecord {
    Plain(String),
    Build {
        #[serde(rename = "BuildRoom")]
        doorway: String,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Before {
    kind: KindName,
    doorway: Option<String>,
    room: Option<String>,
    entrance: Option<EntranceRecord>,
    start: Option<NamedStart>,
    flashback: Option<RoomStart>,
    defeated: Option<Vec<String>>,
    items: Option<Vec<Item>>,
    beams: Option<Vec<Beam>>,
    suit: Option<Vec<Item>>,
    calls: Option<Vec<CallRecord>>,
    blocks_run: Option<bool>,
    preface: Option<String>,
    reached: Option<Reached>,
    later: Option<Vec<Reached>>,
    reply_late: Option<bool>,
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
    Placed { placed: NonZeroUsize },
}

impl Reached {
    const fn progress(self) -> RoomLoadProgress {
        match self {
            Self::Word(progress) => progress,
            Self::Gone { gone } => RoomLoadProgress::Gone(gone),
            Self::Placed { placed } => RoomLoadProgress::Placed(placed),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct After {
    refused: Option<String>,
    version: Option<String>,
    done: Option<Vec<String>>,
    let_go: Option<Vec<Belonging>>,
    view: Option<ViewRecord>,
    cells: Option<String>,
    screens: Option<ScreensRecord>,
    screens_after_own: Option<ScreenKind>,
    camera: Option<CameraRecord>,
    placements: Option<Vec<(String, [u16; 2])>>,
    sealed: Option<Vec<[u16; 2]>>,
    kind_at: Option<KindAt>,
    door_placement: Option<String>,
    cap_placed: Option<bool>,
    map: Option<MapRecord>,
    actors: Option<ActorsRecord>,
    random: Option<u16>,
    goal_rows: Option<Rows>,
    screen_rows: Option<Rows>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewRecord {
    affine: bool,
    split: String,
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

#[derive(Deserialize, Debug)]
#[serde(untagged)]
enum ClearingRecord {
    Count(usize),
    Word(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ActorsRecord {
    gone: Option<Vec<usize>>,
    clearings: Option<Vec<ClearingRecord>>,
    graphics: Option<bool>,
    placed: Option<Vec<(String, usize)>>,
    givings: Option<Vec<usize>>,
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
const NAMED_ROWS: [&str; 30] = [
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
    "LampColours",
    "CrawlerColours",
    "WispColours",
    "VentGlow",
    "LampGlow",
];
const GLOW_LENGTH: usize = 3;
const VENT_GLOW_FROM: u8 = 1;
const LAMP_GLOW_FROM: u8 = 0;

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

fn glow_from(name: &str) -> Option<u8> {
    match name {
        "VentGlow" => Some(VENT_GLOW_FROM),
        "LampGlow" => Some(LAMP_GLOW_FROM),
        _ => None,
    }
}

fn layered(layers: &[String]) -> [Colour; ROW_COLOURS] {
    let mut colours = [Colour::new(OLD_COLOUR).unwrap(); ROW_COLOURS];
    for name in layers {
        let source = row(name).0;
        let (from, length) =
            glow_from(name).map_or((0, ROW_COLOURS), |from| (usize::from(from), GLOW_LENGTH));
        colours[from..from.strict_add(length)].copy_from_slice(&source[..length]);
    }
    colours
}

const COLUMNS: u8 = 32;
const ROWS: u16 = 16;
const CELL_SETS: [(&str, u16); 5] = [
    ("Old", 100),
    ("CalmCells", 101),
    ("BackCells", 102),
    ("EscapeCells", 103),
    ("MixedCells", 104),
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
        .flat_map(|_| 0..COLUMNS)
        .map(|_| RoomCell {
            kind: CellKind::Air,
            mark: Mark::Number(0),
            look: Look::unflipped(picture),
        })
        .collect();
    RoomCells::new(COLUMNS, cells).unwrap()
}

const ROOMS: [(&str, u16); 19] = [
    ("Hall", 1),
    ("BadTiles", 2),
    ("BadSpecies", 3),
    ("BadScreens", 4),
    ("BadPlace", 5),
    ("BadExit", 6),
    ("Vast", 7),
    ("BadPart", 8),
    ("BadFamily", 9),
    ("Attic", 10),
    ("Flat", 11),
    ("BadSlope", 12),
    ("FarSlope", 13),
    ("MarklessDoor", 14),
    ("UnlistedDoor", 15),
    ("ExitNowhere", 16),
    ("BadAnswer", 17),
    ("FarBoth", 18),
    ("MixedDoors", 19),
];
const DOORWAYS: [(&str, u16); 6] = [
    ("IntoShaft", 1),
    ("FromVault", 2),
    ("IntoVast", 3),
    ("IntoAttic", 4),
    ("IntoCellar", 5),
    ("Nowhere", 6),
];
const SPECIES: [(&str, u16); 7] = [
    ("Drone", 1),
    ("Vent", 2),
    ("Hatch", 3),
    ("Lamp", 4),
    ("Crawler", 5),
    ("Ghost", 6),
    ("Wisp", 7),
];
const STEEL: TilesetId = TilesetId(1);
const RUST: TilesetId = TilesetId(2);
const GLASS: TilesetId = TilesetId(3);
const VERSIONS: [&str; 3] = ["Escape", "Back", "Mixed"];
const USUAL: &str = "Calm";
const DOOR_TOP: [u16; 2] = [31, 8];

fn named(table: &[(&str, u16)], name: &str) -> u16 {
    table
        .iter()
        .find(|(listed, _)| *listed == name)
        .unwrap_or_else(|| panic!("unknown name {name}"))
        .1
}

fn room_id(name: &str) -> RoomId {
    RoomId(named(&ROOMS, name))
}

fn doorway(name: &str) -> DoorwayId {
    DoorwayId(named(&DOORWAYS, name))
}

fn species(name: &str) -> Species {
    Species(named(&SPECIES, name))
}

fn family(name: &str) -> ActorFamily {
    match name {
        "Vent" => ActorFamily::Ceres(CeresEntry::Vent(VentMount::Facing(VentFacing::Up))),
        "Drone" => ActorFamily::Ceres(CeresEntry::Door(DoorEntry::Door(Side::Left))),
        "Hatch" => ActorFamily::Ceres(CeresEntry::Door(DoorEntry::Door(Side::Right))),
        "Lamp" => ActorFamily::Ceres(CeresEntry::Door(DoorEntry::ShaftDoor)),
        "Wisp" => ActorFamily::Ceres(CeresEntry::Vent(VentMount::ShaftLeft)),
        other => ActorFamily::Other(species(other)),
    }
}

fn family_name(family: ActorFamily) -> &'static str {
    ["Vent", "Drone", "Hatch", "Lamp", "Crawler", "Wisp"]
        .into_iter()
        .find(|&name| self::family(name) == family)
        .unwrap()
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

fn species_rows(list: &[(&str, u8)]) -> Vec<SpeciesRow> {
    list.iter()
        .map(|&(name, row)| SpeciesRow {
            species: species(name),
            row: SpriteRow::new(row).unwrap(),
        })
        .collect()
}

fn population(names: &[&str]) -> Vec<PopulationEntry> {
    names
        .iter()
        .map(|&name| PopulationEntry {
            family: family(name),
            place: Pair {
                x: Wrapping(64),
                y: Wrapping(64),
            },
        })
        .collect()
}

const fn no_blocks() -> RoomContent {
    RoomContent {
        reactions: BTreeMap::new(),
        doors: Vec::new(),
    }
}

fn calm(cells_name: &str) -> VersionPlan {
    VersionPlan {
        cells: cells(cells_name),
        slopes: PackedSlopes(Vec::new()),
        blocks: no_blocks(),
        screens: VersionScreens::Own(vec![ScreenKind::Open, ScreenKind::Closed]),
        placements: Vec::new(),
        tileset: STEEL,
        patches: Vec::new(),
        species: species_rows(&[("Drone", 1)]),
        population: population(&["Drone"]),
        setup: VersionSetup::Nothing,
    }
}

fn escape_screens() -> [ScreenKind; SCREEN_COUNT] {
    core::array::from_fn(|i| {
        if i % 3 == 0 {
            ScreenKind::Closed
        } else {
            ScreenKind::Open
        }
    })
}

fn escape() -> VersionPlan {
    VersionPlan {
        screens: VersionScreens::Table(escape_screens()),
        placements: vec![
            Placement::Scroll {
                cell: cell([3, 4]),
                changes: Vec::new(),
            },
            Placement::StandIn {
                cell: cell(DOOR_TOP),
                way: StandInWay::Across,
                reach: -1,
            },
        ],
        tileset: RUST,
        species: species_rows(&[("Drone", 1), ("Vent", 3), ("Lamp", 2)]),
        population: population(&["Vent", "Vent", "Drone", "Lamp"]),
        setup: VersionSetup::Shaft {
            version: ShaftVersion::Escape,
            door_top: cell(DOOR_TOP),
        },
        ..calm("EscapeCells")
    }
}

fn mixed() -> VersionPlan {
    VersionPlan {
        species: species_rows(&[("Vent", 3), ("Hatch", 3), ("Drone", 4)]),
        population: population(&["Vent", "Hatch", "Drone"]),
        ..calm("CalmCells")
    }
}

const fn heights([while_not_rising, while_rising]: [u16; 2]) -> Heights {
    Heights {
        while_not_rising: Wrapping(while_not_rising),
        while_rising: Wrapping(while_rising),
    }
}

const HALL_SIZE: Pair<u8> = Pair { x: 2, y: 1 };

fn place(doorway_name: Option<&str>) -> StartPlacePlan {
    StartPlacePlan {
        doorway: doorway_name.map(doorway),
        her: Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        },
        view: ViewPosition(Pair {
            x: Wrapping(0),
            y: Wrapping(0),
        }),
    }
}

fn defeated_condition() -> Condition {
    Condition::Defeated(set_of([BossKind::MainBoss]))
}

fn hall() -> RoomPlan {
    RoomPlan {
        area: Area::Ceres,
        map_place: Pair { x: 3, y: 4 },
        size: HALL_SIZE,
        heights: heights([40, 64]),
        versions: vec![
            ConditionalVersion {
                condition: defeated_condition(),
                plan: escape(),
            },
            ConditionalVersion {
                condition: Condition::EnteredBy(doorway("FromVault")),
                plan: calm("BackCells"),
            },
            ConditionalVersion {
                condition: Condition::Has(Item::MorphBall),
                plan: mixed(),
            },
        ],
        usual: calm("CalmCells"),
        start_places: vec![
            place(Some("FromVault")),
            place(None),
            place(Some("IntoShaft")),
            place(Some("IntoCellar")),
        ],
    }
}

fn faulty(usual: VersionPlan) -> RoomPlan {
    RoomPlan {
        versions: Vec::new(),
        usual,
        start_places: vec![place(None)],
        ..hall()
    }
}

const DOOR_CELL: [u16; 2] = [0, 8];
const LATER_DOOR_CELL: [u16; 2] = [0, 12];
const OUTSIDE: [u16; 2] = [40, 2];
const SLOPE_CELL: [u16; 2] = [2, 3];
const KNOWN_SHAPE: u16 = 1;
const UNKNOWN_SHAPE: u16 = 31;

fn with_cells(cells: &mut RoomCells, at: [u16; 2], mark: Mark) {
    let placed = cells.get_mut(cell(at)).unwrap();
    placed.kind = CellKind::Door;
    placed.mark = mark;
}

fn door_mark(place: u16) -> Mark {
    Mark::Door(DoorMark {
        door: DoorPlace(place),
        flag: false,
    })
}

fn door_cells(marks: &[([u16; 2], Mark)], exits: Vec<DoorExit>) -> VersionPlan {
    let mut plan = calm("CalmCells");
    for (at, mark) in marks {
        with_cells(&mut plan.cells, *at, mark.clone());
    }
    plan.blocks = RoomContent {
        reactions: BTreeMap::new(),
        doors: exits,
    };
    plan
}

fn exit_nowhere() -> Vec<DoorExit> {
    vec![DoorExit {
        key: DoorPlace(0),
        exit: DoorLeads::ToAnotherRoom(doorway("IntoCellar")),
    }]
}

fn slope(at: [u16; 2], shape: u16) -> PackedSlopes {
    PackedSlopes(vec![PackedSlope {
        at: cell(at),
        shape: ShapeNumber(shape),
        flip: Flip::None,
        flag: false,
    }])
}

fn stand_in(at: [u16; 2]) -> Vec<Placement> {
    vec![Placement::StandIn {
        cell: cell(at),
        way: StandInWay::Across,
        reach: -1,
    }]
}

fn door_faults() -> Vec<(&'static str, RoomPlan)> {
    vec![
        (
            "MarklessDoor",
            faulty(door_cells(&[(DOOR_CELL, Mark::Number(0))], Vec::new())),
        ),
        (
            "UnlistedDoor",
            faulty(door_cells(&[(DOOR_CELL, door_mark(2))], Vec::new())),
        ),
        (
            "ExitNowhere",
            faulty(door_cells(&[(DOOR_CELL, door_mark(0))], exit_nowhere())),
        ),
        (
            "MixedDoors",
            faulty(door_cells(
                &[
                    (DOOR_CELL, door_mark(0)),
                    (LATER_DOOR_CELL, Mark::Number(0)),
                ],
                exit_nowhere(),
            )),
        ),
    ]
}

fn slope_faults() -> Vec<(&'static str, RoomPlan)> {
    vec![
        (
            "BadSlope",
            faulty(VersionPlan {
                slopes: slope(SLOPE_CELL, UNKNOWN_SHAPE),
                ..calm("CalmCells")
            }),
        ),
        (
            "FarSlope",
            faulty(VersionPlan {
                slopes: slope(OUTSIDE, KNOWN_SHAPE),
                ..calm("CalmCells")
            }),
        ),
        (
            "FarBoth",
            faulty(VersionPlan {
                placements: stand_in(OUTSIDE),
                slopes: slope(SLOPE_CELL, UNKNOWN_SHAPE),
                ..calm("CalmCells")
            }),
        ),
        (
            "Flat",
            RoomPlan {
                size: Pair { x: 0, y: 1 },
                ..faulty(VersionPlan {
                    screens: VersionScreens::Own(Vec::new()),
                    ..calm("CalmCells")
                })
            },
        ),
        (
            "BadAnswer",
            faulty(VersionPlan {
                species: species_rows(&[("Wisp", 2)]),
                population: population(&["Wisp"]),
                ..calm("CalmCells")
            }),
        ),
    ]
}

fn bad_rooms() -> Vec<(&'static str, RoomPlan)> {
    let vast_screens = vec![ScreenKind::Open; 56];
    vec![
        (
            "BadTiles",
            faulty(VersionPlan {
                tileset: GLASS,
                ..calm("CalmCells")
            }),
        ),
        (
            "BadSpecies",
            faulty(VersionPlan {
                species: species_rows(&[("Ghost", 2)]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadScreens",
            faulty(VersionPlan {
                screens: VersionScreens::Own(vec![ScreenKind::Open]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadPlace",
            faulty(VersionPlan {
                placements: stand_in(OUTSIDE),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadExit",
            faulty(VersionPlan {
                blocks: RoomContent {
                    reactions: BTreeMap::new(),
                    doors: vec![DoorExit {
                        key: DoorPlace(1),
                        exit: DoorLeads::ToAnotherRoom(doorway("FromVault")),
                    }],
                },
                ..calm("CalmCells")
            }),
        ),
        (
            "Vast",
            RoomPlan {
                size: Pair { x: 8, y: 7 },
                ..faulty(VersionPlan {
                    screens: VersionScreens::Own(vast_screens),
                    ..calm("CalmCells")
                })
            },
        ),
        (
            "BadPart",
            faulty(VersionPlan {
                placements: vec![Placement::OtherPart],
                ..calm("CalmCells")
            }),
        ),
        (
            "BadFamily",
            faulty(VersionPlan {
                species: species_rows(&[("Crawler", 2)]),
                population: population(&["Crawler"]),
                ..calm("CalmCells")
            }),
        ),
    ]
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

fn doorway_plan(room: &str, rule: DoorRule) -> DoorwayPlan {
    DoorwayPlan {
        room: room_id(room),
        rule,
        items_dark: false,
    }
}

fn content() -> LoaderContent {
    let mut rooms = BTreeMap::from([(room_id("Hall"), hall())]);
    rooms.extend(
        bad_rooms()
            .into_iter()
            .chain(door_faults())
            .chain(slope_faults())
            .map(|(name, plan)| (room_id(name), plan)),
    );
    let mut named_starts = EnumMap::default();
    named_starts[NamedStart::LandingSite] = Some(NamedPlace {
        room: room_id("Hall"),
        place: StartPlace(1),
    });
    named_starts[NamedStart::StationStart] = Some(NamedPlace {
        room: room_id("Hall"),
        place: StartPlace(2),
    });
    LoaderContent {
        rooms,
        doorways: BTreeMap::from([
            (
                doorway("IntoShaft"),
                doorway_plan("Hall", DoorRule::ToCeresElevatorShaft),
            ),
            (
                doorway("FromVault"),
                doorway_plan("Hall", DoorRule::Nothing),
            ),
            (doorway("IntoVast"), doorway_plan("Vast", DoorRule::Nothing)),
            (
                doorway("IntoAttic"),
                doorway_plan("Attic", DoorRule::Nothing),
            ),
        ]),
        named_starts,
        tilesets: BTreeMap::from([
            (
                STEEL,
                Tileset {
                    rows: rows("Steel"),
                },
            ),
            (RUST, Tileset { rows: rows("Rust") }),
        ]),
        species: SPECIES
            .iter()
            .filter(|(name, _)| *name != "Ghost")
            .map(|&(name, id)| (Species(id), row(&format!("{name}Colours"))))
            .collect(),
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
        slope_shapes: SlopeShapes(BTreeMap::from([(
            ShapeNumber(KNOWN_SHAPE),
            SlopeShape::Square([[true; 2]; 2]),
        )])),
        flashbacks: FlashbackRooms {
            fight: intro_grid(FIGHT_PICTURE, 0),
            discovery: intro_grid(DISCOVERY_PICTURE, 0),
        },
    }
}

const OLD_ACTORS: [usize; 2] = [0, 1];
const FIRST_RANDOM: u16 = 19;
const BASE_SPLIT: ViewSplit = ViewSplit::HudAbove(ScreenLines(20));

fn old_palette() -> Palette {
    Palette([Colour::new(OLD_COLOUR).unwrap(); PALETTE_SLOTS])
}

fn old_screens() -> Screens {
    Screens {
        size: ScreensSize::new(1, 1).unwrap(),
        kinds: [ScreenKind::Short; SCREEN_COUNT],
    }
}

struct Owners {
    blocks: tilemap::State,
    blocks_content: RoomContent,
    packed_slopes: PackedSlopes,
    door_cells: Vec<DoorCell>,
    view: RoomView,
    camera: camera::Room,
    map: hud::Room,
    area: Area,
    palettes: Palettes,
    random: RandomSequence,
    intro_grid: CollisionGrid,
    intro_her: IntroActor,
}

impl Owners {
    fn play_room(&mut self) -> PlayRoom<'_> {
        PlayRoom {
            blocks: &mut self.blocks,
            blocks_content: &mut self.blocks_content,
            packed_slopes: &mut self.packed_slopes,
            door_cells: &mut self.door_cells,
            view: &mut self.view,
            camera: &mut self.camera,
            map: &mut self.map,
            area: &mut self.area,
            palettes: &mut self.palettes,
            random: &mut self.random,
        }
    }
}

fn owners() -> Owners {
    let mut places = Places::default();
    places.0[0] = Place::OtherPart;
    places.0[1] = Place::OtherPart;
    Owners {
        blocks: tilemap::State {
            cells: cells(OLD),
            places,
            screens: old_screens(),
        },
        blocks_content: no_blocks(),
        packed_slopes: PackedSlopes(Vec::new()),
        door_cells: Vec::new(),
        palettes: Palettes {
            current: old_palette(),
            target: old_palette(),
        },
        view: RoomView {
            split: BASE_SPLIT,
            ..SHAFT_ENTRY_VIEW
        },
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
        random: RandomSequence {
            number: RandomNumber(FIRST_RANDOM),
        },
        intro_grid: intro_grid(INTRO_OLD_PICTURE, 1),
        intro_her: IntroActor {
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
    run.inventory.beams_switched_on = before.beams.as_ref().map_or_else(
        || set_of([Beam::Wave]),
        |beams| members(beams.iter().copied()),
    );
    for item in before.suit.iter().flatten() {
        run.inventory.items_switched_on[*item] = true;
    }
    for item in before.items.iter().flatten() {
        run.inventory.items[*item] = true;
    }
    for boss in before.defeated.iter().flatten() {
        assert_eq!(boss, "CeresRidley");
        run.defeated[Area::Ceres] = set_of([BossKind::MainBoss]);
    }
    run
}

fn room_call(record: &CallRecord, held: DoorwayId) -> RoomCall {
    let name = match record {
        CallRecord::Plain(name) => name.as_str(),
        CallRecord::Build { doorway: other } => return RoomCall::BuildRoom(doorway(other)),
    };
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

#[derive(Default)]
struct Seen {
    refused: Option<RoomLoadRefusal>,
    events: Vec<RoomLoadEvent>,
    standing: Vec<usize>,
    gone: Vec<usize>,
    answer_waiting: Option<FamiliesAnswer>,
}

struct Outcome {
    state: Option<RoomLoadState>,
    owners: Owners,
    seen: Seen,
}

fn kind_of(before: &Before) -> Option<LoadKind> {
    Some(match before.kind {
        KindName::Passage => LoadKind::Passage(doorway(before.doorway.as_deref().unwrap())),
        KindName::Start => LoadKind::Start(before.start.map_or_else(
            || RoomLoadRequest::Into {
                room: room_id(before.room.as_deref().unwrap()),
                entrance: match before.entrance.clone().unwrap() {
                    EntranceRecord::Doorway(name) => Entrance::Doorway(doorway(&name)),
                    EntranceRecord::Place { place } => Entrance::Place(StartPlace(place)),
                },
            },
            RoomLoadRequest::Named,
        )),
        KindName::Flashback => return None,
    })
}

fn cues(before: &Before) -> Vec<LoadCue> {
    match before.kind {
        KindName::Passage => {
            let held = doorway(before.doorway.as_deref().unwrap());
            before
                .calls
                .iter()
                .flatten()
                .map(|call| LoadCue::Call(room_call(call, held)))
                .collect()
        }
        KindName::Start => vec![LoadCue::Preface(preface(
            before.preface.as_deref().unwrap(),
        ))],
        KindName::Flashback => Vec::new(),
    }
}

struct Families<'c> {
    content: &'c LoaderContent,
    late_first: bool,
}

fn destination(state: Option<&RoomLoadState>) -> Option<RoomVersion> {
    match state?.stands {
        LoadStands::Choosing(_) => None,
        LoadStands::Loading(loading) => Some(loading.destination),
        LoadStands::Done(destination) => Some(destination),
    }
}

fn plan_of<'c>(content: &'c LoaderContent, state: Option<&RoomLoadState>) -> &'c VersionPlan {
    let destination = destination(state).unwrap();
    content.rooms[&destination.room]
        .version(destination.version)
        .unwrap()
}

impl Families<'_> {
    fn answer(&self, state: &RoomLoadState, population: &Population) -> FamiliesAnswer {
        let plan = plan_of(self.content, Some(state));
        let mut random = RandomSequence {
            number: population.random,
        };
        let mut colours = Vec::new();
        for entry in &population.entries {
            let name = family_name(entry.family);
            if name == "Wisp" {
                return FamiliesAnswer::Unsupported;
            }
            let row_of = || {
                plan.species
                    .iter()
                    .find(|listed| listed.species == species(name))
                    .unwrap()
                    .row
            };
            let glow = format!("{name}Glow");
            if name == "Vent" {
                advance_random(&mut random);
            }
            if let Some(from) = glow_from(&glow) {
                colours.push(ColourRun {
                    row: row_of(),
                    from: ColourInRow::new(from).unwrap(),
                    colours: row(&glow).0[..GLOW_LENGTH].to_vec(),
                });
            }
        }
        FamiliesAnswer::Reply(PopulationReply {
            colours,
            random: random.number,
        })
    }
}

struct Turns<'c> {
    content: &'c LoaderContent,
    run: Progress,
    passage_runs: Set<Activity>,
    families: Families<'c>,
}

impl Turns<'_> {
    fn take(&mut self, outcome: &mut Outcome, cue: LoadCue, platform: RoomLoadProgress) {
        let mut cue = cue;
        let mut answer = outcome.seen.answer_waiting.take();
        loop {
            let turn = LoadTurn {
                cue,
                content: self.content,
                run: &self.run,
                stage: Stage::Calm,
                platform_progress: platform,
                passage_runs: self.passage_runs,
                answer: answer.take(),
            };
            let state = outcome.state.as_mut().unwrap();
            let events = match state.turn(&mut outcome.owners.play_room(), &turn) {
                Ok(events) => events,
                Err(refusal) => {
                    outcome.seen.refused = Some(refusal);
                    if refusal == RoomLoadRefusal::FamilyUnsupported {
                        outcome.seen.answer_waiting = turn.answer;
                    }
                    return;
                }
            };
            outcome.seen.refused = None;
            for event in &events {
                if let RoomLoadEvent::Clearing(clearing) = event {
                    let standing = &mut outcome.seen.standing;
                    let count = match clearing {
                        Clearing::Whole => standing.len(),
                        Clearing::Leave(count) => (*count).min(standing.len()),
                    };
                    outcome.seen.gone.extend(standing.drain(..count));
                }
            }
            let given = events.iter().find_map(|event| {
                let RoomLoadEvent::Population(population) = event else {
                    return None;
                };
                Some(population.clone())
            });
            outcome.seen.events.extend(events);
            let Some(population) = given else { return };
            let answered = self.families.answer(state, &population);
            if self.families.late_first {
                self.families.late_first = false;
                outcome.seen.answer_waiting = Some(answered);
                return;
            }
            answer = Some(answered);
            cue = LoadCue::Frame;
        }
    }
}

fn run(vector: &Vector, content: &LoaderContent) -> Outcome {
    let before = &vector.before;
    let mut outcome = Outcome {
        state: None,
        owners: owners(),
        seen: Seen {
            standing: OLD_ACTORS.to_vec(),
            ..Seen::default()
        },
    };
    if before.kind == KindName::Flashback {
        let mut load = FlashbackLoad::new(before.flashback.unwrap());
        let owners = &mut outcome.owners;
        owners.intro_grid = load
            .turn(&content.flashbacks, &mut owners.intro_her)
            .expect("a flashback opens its grid");
        assert!(load.done);
        return outcome;
    }
    outcome.state = Some(RoomLoadState::new(kind_of(before).unwrap()));
    let mut passage_runs = Set::default();
    passage_runs[Activity::Blocks] = before.blocks_run == Some(true);
    let mut turns = Turns {
        content,
        run: run_of(before),
        passage_runs,
        families: Families {
            content,
            late_first: before.reply_late == Some(true),
        },
    };
    let reached = before
        .reached
        .map_or(RoomLoadProgress::Done, Reached::progress);
    for cue in cues(before) {
        turns.take(&mut outcome, cue, reached);
    }
    if before.restores == Some(true) {
        let saved = toml::to_string(&outcome.state).expect("a saved load");
        outcome.state = Some(toml::from_str(&saved).expect("a restored load"));
        let then = before.then.as_ref().expect("a restored load's next report");
        turns.take(&mut outcome, LoadCue::Frame, then.reached.progress());
    } else {
        assert!(before.then.is_none());
    }
    for later in before.later.iter().flatten() {
        turns.take(&mut outcome, LoadCue::Frame, later.progress());
    }
    outcome
}

const fn part(step: RoomLoadStep) -> Option<&'static str> {
    match step {
        RoomLoadStep::Await(_) => None,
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

fn done(state: Option<&RoomLoadState>) -> Vec<String> {
    let Some(state) = state else {
        return Vec::new();
    };
    let script = script(state.kind);
    let cursor = match state.stands {
        LoadStands::Choosing(cursor) => Some(cursor),
        LoadStands::Loading(loading) => Some(loading.cursor),
        LoadStands::Done(_) => None,
    };
    let reached = cursor.map_or(script.0.len(), |cursor| match cursor.at {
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

fn version_name(state: Option<&RoomLoadState>) -> String {
    match destination(state).map(|destination| destination.version) {
        Some(Version::Conditional(index)) => VERSIONS[index].to_owned(),
        Some(Version::Default) => USUAL.to_owned(),
        None => "none chosen".to_owned(),
    }
}

fn looks_name(outcome: &Outcome) -> String {
    let intro_picture = outcome.owners.intro_grid.cells[0].look.picture.index();
    let named_intro = [(FIGHT_PICTURE, "Fight"), (DISCOVERY_PICTURE, "Discovery")]
        .iter()
        .find(|(picture, _)| *picture == intro_picture);
    if let Some((_, name)) = named_intro {
        return (*name).to_owned();
    }
    let looks: Vec<u16> = outcome
        .owners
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

fn hall_screens_size() -> ScreensSize {
    ScreensSize::new(HALL_SIZE.x, HALL_SIZE.y).unwrap()
}

fn screens_expected(record: &ScreensRecord) -> Screens {
    match record {
        ScreensRecord::Named(name) => {
            assert_eq!(name, OLD);
            old_screens()
        }
        ScreensRecord::Table { table } => {
            assert_eq!(table, "EscapeScreens");
            Screens {
                size: hall_screens_size(),
                kinds: escape_screens(),
            }
        }
        ScreensRecord::Own { own, rest } => {
            assert_eq!(rest, "Kept");
            let mut kinds = [ScreenKind::Short; SCREEN_COUNT];
            kinds[..own.len()].copy_from_slice(own);
            Screens {
                size: hall_screens_size(),
                kinds,
            }
        }
    }
}

fn placements_now(outcome: &Outcome) -> Vec<(String, [u16; 2])> {
    let blocks = &outcome.owners.blocks;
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
    let blocks = &outcome.owners.blocks.cells;
    (0..blocks.cells().len())
        .filter_map(|count| blocks.cell_at(count))
        .filter(|&at| blocks.get(at).unwrap().kind == CellKind::Solid)
        .map(|at| [at.x, at.y])
        .collect()
}

fn rows_now(palette: &Palette, expected: &Rows) -> Vec<(String, String, String)> {
    let row_of = |number: usize| -> &[Colour] {
        &palette.0[number.strict_mul(ROW_COLOURS)..number.strict_add(1).strict_mul(ROW_COLOURS)]
    };
    let old = layered(&[]);
    let wanted: Vec<(usize, [Colour; ROW_COLOURS])> = match expected {
        Rows::Named(name) => {
            assert_eq!(name, OLD);
            (0..PALETTE_SLOTS / ROW_COLOURS)
                .map(|number| (number, old))
                .collect()
        }
        Rows::Listed(rows) => rows
            .iter()
            .map(|(key, record)| {
                let number: usize = key.strip_prefix('r').unwrap().parse().unwrap();
                let wanted = match record {
                    RowRecord::One(name) if name == OLD => old,
                    RowRecord::One(name) => layered(core::slice::from_ref(name)),
                    RowRecord::Layers(layers) => layered(layers),
                };
                (number, wanted)
            })
            .collect(),
    };
    wanted
        .into_iter()
        .map(|(number, wanted)| {
            (
                format!("r{number}"),
                format!("{wanted:?}"),
                format!("{:?}", row_of(number)),
            )
        })
        .collect()
}

fn members<K: enum_map::Enum>(listed: impl Iterator<Item = K>) -> Set<K> {
    listed.map(|member| (member, true)).collect()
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

fn differences(vector: &Vector, outcome: &Outcome, content: &LoaderContent) -> Vec<String> {
    let mut found = Found(Vec::new());
    check_progress(&vector.after, outcome, &mut found);
    check_layout(&vector.after, outcome, content, &mut found);
    check_setup(&vector.after, outcome, &mut found);
    check_actors(&vector.after, outcome, &mut found);
    check_colours(&vector.after, outcome, &mut found);
    found.0
}

fn split_name(split: ViewSplit) -> &'static str {
    match split {
        ViewSplit::Unsplit => "Unsplit",
        ViewSplit::HudAbove(lines) if lines == HUD_LINES => "HudAbove",
        ViewSplit::HudAbove(_) => "Split",
    }
}

fn name_of(debug: &str) -> String {
    debug.split('(').next().unwrap_or_default().to_owned()
}

fn check_progress(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    let state = outcome.state.as_ref();
    found.check(
        "refused",
        after.refused.as_deref().unwrap_or("None"),
        outcome.seen.refused.map_or_else(
            || "None".to_owned(),
            |refusal| name_of(&format!("{refusal:?}")),
        ),
    );
    if let Some(version) = &after.version {
        found.check("version", version, version_name(state));
    }
    if let Some(expected) = &after.done {
        found.check(
            "done",
            format!("{expected:?}"),
            format!("{:?}", done(state)),
        );
    }
    if let Some(expected) = &after.let_go {
        let gone = outcome.seen.events.iter().filter_map(|event| {
            let RoomLoadEvent::LetGo(belonging) = event else {
                return None;
            };
            Some(*belonging)
        });
        found.check(
            "let_go",
            format!("{:?}", members(expected.iter().copied())),
            format!("{:?}", members(gone)),
        );
    }
    if let Some(view) = &after.view {
        found.check(
            "view",
            format!("{} {}", view.affine, view.split),
            format!("{} {}", play.view.affine, split_name(play.view.split)),
        );
    }
    if let Some(expected) = &after.cells {
        found.check("cells", expected, looks_name(outcome));
    }
}

fn check_layout(after: &After, outcome: &Outcome, content: &LoaderContent, found: &mut Found) {
    let play = &outcome.owners;
    if let Some(record) = &after.screens {
        found.check(
            "screens",
            format!("{:?}", screens_expected(record)),
            format!("{:?}", play.blocks.screens),
        );
    }
    if let Some(kind) = after.screens_after_own {
        let own = usize::from(HALL_SIZE.x).strict_mul(usize::from(HALL_SIZE.y));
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
        let run = match &plan_of(content, outcome.state.as_ref()).screens {
            VersionScreens::Table(kinds) => kinds.to_vec(),
            VersionScreens::Own(own) => own.clone(),
        };
        let expected =
            camera::Room::new(run, Pair { x: across, y: down }, heights(camera.heights)).unwrap();
        found.check(
            "camera",
            "the room's camera",
            if expected == play.camera {
                "the room's camera".to_owned()
            } else {
                format!("{:?}", play.camera)
            },
        );
        let built = outcome.seen.events.contains(&RoomLoadEvent::RoomBuilt);
        found.check("camera built", camera.built.to_string(), built.to_string());
    }
}

fn door_placement(outcome: &Outcome) -> &'static str {
    let setup = outcome.seen.events.iter().find_map(|event| {
        let RoomLoadEvent::SetUp(setup) = event else {
            return None;
        };
        Some(*setup)
    });
    match setup {
        Some(RoomSetup::Sealed(DoorPlacement::Pending(_))) => "Pending",
        Some(RoomSetup::Sealed(DoorPlacement::Absent)) => "Absent",
        Some(RoomSetup::Unchanged) | None => "None",
    }
}

fn check_setup(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    if let Some(expected) = &after.placements {
        found.check(
            "placements",
            format!("{expected:?}"),
            format!("{:?}", placements_now(outcome)),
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
    if let Some(expected) = &after.door_placement {
        found.check("door_placement", expected, door_placement(outcome));
    }
    if let Some(cap) = after.cap_placed {
        let placed = outcome
            .seen
            .events
            .iter()
            .any(|event| matches!(event, RoomLoadEvent::CapBehindHer(_)));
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

fn clearings_now(outcome: &Outcome) -> Vec<String> {
    outcome
        .seen
        .events
        .iter()
        .filter_map(|event| {
            let RoomLoadEvent::Clearing(clearing) = event else {
                return None;
            };
            Some(match clearing {
                Clearing::Whole => "Whole".to_owned(),
                Clearing::Leave(count) => count.to_string(),
            })
        })
        .collect()
}

fn givings_now(outcome: &Outcome) -> Vec<&Population> {
    outcome
        .seen
        .events
        .iter()
        .filter_map(|event| {
            let RoomLoadEvent::Population(population) = event else {
                return None;
            };
            Some(population)
        })
        .collect()
}

fn check_actors(after: &After, outcome: &Outcome, found: &mut Found) {
    if let Some(actors) = &after.actors {
        if let Some(gone) = &actors.gone {
            found.check(
                "actors gone",
                format!("{gone:?}"),
                format!("{:?}", outcome.seen.gone),
            );
        }
        if let Some(clearings) = &actors.clearings {
            let expected: Vec<String> = clearings
                .iter()
                .map(|clearing| match clearing {
                    ClearingRecord::Count(count) => count.to_string(),
                    ClearingRecord::Word(word) => word.clone(),
                })
                .collect();
            found.check(
                "actors clearings",
                format!("{expected:?}"),
                format!("{:?}", clearings_now(outcome)),
            );
        }
        if let Some(graphics) = actors.graphics {
            let has = outcome.state.is_some_and(|state| match state.stands {
                LoadStands::Choosing(_) => false,
                LoadStands::Loading(loading) => loading.actors.reached.has_graphics(),
                LoadStands::Done(_) => true,
            });
            found.check("actors graphics", graphics.to_string(), has.to_string());
        }
        let givings = givings_now(outcome);
        if let Some(placed) = &actors.placed {
            let actual: Vec<(String, usize)> = givings
                .iter()
                .flat_map(|population| {
                    population
                        .slotted()
                        .map(|(slot, entry)| (family_name(entry.family).to_owned(), slot.0))
                })
                .collect();
            found.check(
                "actors placed",
                format!("{placed:?}"),
                format!("{actual:?}"),
            );
        }
        if let Some(expected) = &actors.givings {
            let actual: Vec<usize> = givings
                .iter()
                .map(|population| population.entries.len())
                .collect();
            found.check(
                "actors givings",
                format!("{expected:?}"),
                format!("{actual:?}"),
            );
        }
    }
    if let Some(random) = after.random {
        found.check(
            "random",
            random.to_string(),
            outcome.owners.random.number.0.to_string(),
        );
    }
}

fn check_colours(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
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
    let content = content();
    let mut failures = Vec::new();
    for vector in &vectors {
        assert_eq!(vector.source, "constructed", "{}", vector.id);
        assert!(!vector.entries.is_empty(), "{}", vector.id);
        let outcome = run(vector, &content);
        let found = differences(vector, &outcome, &content);
        if !found.is_empty() {
            failures.push(format!("{}: {found:?}", vector.id));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_reply_lays_its_rows_where_the_palette_says() {
    let mut palette = old_palette();
    palette.lay(
        PaletteRow::Sprite(SpriteRow::new(3).unwrap()),
        ColourInRow::new(1).unwrap(),
        &row("VentGlow").0[..GLOW_LENGTH],
    );
    let expected = layered(&["VentGlow".to_owned()]);
    let laid = &palette.0[11 * ROW_COLOURS..12 * ROW_COLOURS];
    assert_eq!(laid, &expected[..]);
}
