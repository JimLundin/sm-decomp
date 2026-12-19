#![cfg(test)]

use core::num::Wrapping;
use std::borrow::Cow;
use std::collections::BTreeMap;

use actors::bosses::ridley::outcome::CeresDefeat;
use actors::population::entry::{CeresEntry, DoorEntry, VentMount};
use actors::vent::puff::VentFacing;
use actors::{
    ActorFamily, ColourRun, FamiliesAnswer, Population, PopulationEntry, PopulationReply, Species,
};
use camera::{Heights, ViewPosition};
use effects::haze::HazeColour;
use enum_map::EnumMap;
use render::{
    ActorOwner, ActorSet, Colour, ColourOwner, OwnerSets, PALETTE_SLOTS, Palette, Palettes,
    ROW_COLOURS, RowColours, SeenColours, SpriteSet, TileColours, TileSet,
};
use rooms::doors::{DoorCell, DoorRule, Phase, RoomLoadCompletion, RoomMusic};
use rooms::intro_rooms::state::{CollisionGrid, DemoPad, GridSize, IntroActor, RoomStart};
use rooms::landing_load::{Bytes, LoadPhase, Upload, UploadContent, UploadDestination};
use rooms::loader::{
    BeamColours, Belonging, ConditionalVersion, DoorwayPlan, EachSuitColours, Entrance,
    FlashbackLoad, FlashbackLoadProgress, FlashbackRooms, HazePlacement, HerColours, LoadTurn,
    LoaderContent, LoaderPlans, NamedPlace, PlayRoom, PopulationWorkStarts, RoomId, RoomLoad,
    RoomLoadEvent, RoomLoadOutput, RoomPlan, RoomVersion, SpeciesRow, StartPlace, StartPlacePlan,
    Tileset, TilesetId, VersionPlan, VersionSetup,
};
use rooms::shaft_entry::door::{RoomSetup, ShaftVersion};
use rooms::shaft_entry::state::{DoorPlacement, RoomView, ScreenLines, ViewSplit};
use rooms::shaft_entry::view::{HUD_LINES, SHAFT_ENTRY_VIEW};
use rooms::{NamedStart, RoomLoadRefusal, RoomLoadRequest};
use serde::Deserialize;
use session::progress::{Condition, Progress, Version};
use shared_random::{RandomNumber, RandomSequence};
use sound::{MusicChange, MusicDelay, MusicHeard, MusicPasses, MusicRequest, MusicSet, MusicTrack};
use tilemap::{
    DoorExit, DoorLeads, PackedSlope, PackedSlopes, Place, Placement, Places, RoomCells,
    RoomContent, SCREEN_COUNT, Screens, ScreensAtStart, ScreensSize, SlopeShape, SlopeShapes,
};
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Mark, RoomCell, RoomMarkFlag, ShapeNumber, StandInWay,
};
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
    preface: Option<String>,
    haze_setup: Option<HazeSetupRecord>,
    population_work_starts: Option<u16>,
    family_placement_requests: Option<Vec<String>>,
    family_reply_set: Option<FamilyReplySet>,
}

#[derive(Deserialize, Clone, Copy)]
enum FamilyReplySet {
    Tile,
    Sprite,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct HazeSetupRecord {
    places_haze: HazePlacement,
    seal_top: Option<[u16; 2]>,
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
    drawn_from: Option<u16>,
    random: Option<u16>,
    music: Option<MusicRecord>,
    heading: Option<ColoursRecord>,
    showing: Option<ColoursRecord>,
    palette_rows: Option<PaletteRows>,
    haze: Option<HazeRecord>,
    placement_requests: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum HazeRecord {
    Placed(HazeColour),
    Absent(String),
}

const NO_HAZE: &str = "none";

impl HazeRecord {
    fn expected(&self) -> Option<HazeColour> {
        match self {
            Self::Placed(colour) => Some(*colour),
            Self::Absent(name) => {
                assert_eq!(name, NO_HAZE, "unknown haze");
                None
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ViewRecord {
    affine: rooms::shaft_entry::state::AffineView,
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
    built: ExpectedCameraBuild,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(from = "bool")]
enum ExpectedCameraBuild {
    Prior,
    Built,
}

impl From<bool> for ExpectedCameraBuild {
    fn from(built: bool) -> Self {
        if built { Self::Built } else { Self::Prior }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KindAt {
    cell: [u16; 2],
    kind: CellKind,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MusicRecord {
    set: String,
    track: String,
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
    old: Option<String>,
    placed: Option<Vec<String>>,
    given: Option<bool>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ColoursRecord {
    Named(String),
    Listed(BTreeMap<String, RowRecord>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum RowRecord {
    One(String),
    Layers(Vec<String>),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PaletteRows {
    target_tile: [u16; ROW_COLOURS],
    target_sprite: [u16; ROW_COLOURS],
    current_tile: [u16; ROW_COLOURS],
    current_sprite: [u16; ROW_COLOURS],
}

const OLD: &str = "Old";
const OLD_COLOUR: u16 = 0x7FFF;
const NAMED_COLOURS: [&str; 32] = [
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
    "FlareColours",
    "FlareGlow",
];
const GLOW_LENGTH: usize = 3;
const GLOWS: [&str; 3] = ["VentGlow", "LampGlow", "FlareGlow"];

fn named_colours(name: &str) -> impl Iterator<Item = Colour> {
    let Some(index) = NAMED_COLOURS.iter().position(|&named| named == name) else {
        panic!("unknown colours {name}")
    };
    let base = index.strict_add(1).strict_mul(ROW_COLOURS);
    (base..base.strict_add(ROW_COLOURS))
        .map(|bits| Colour::new(u16::try_from(bits).unwrap()).unwrap())
}

fn colours(name: &str) -> SeenColours {
    let shown: Vec<Colour> = named_colours(name).collect();
    SeenColours(core::array::from_fn(|i| shown[i]))
}

fn tile_colours(tileset: &str) -> TileColours {
    TileColours(core::array::from_fn(|i| {
        let row: Vec<Colour> = named_colours(&format!("{tileset}{i}")).collect();
        RowColours(core::array::from_fn(|colour| row[colour]))
    }))
}

fn glow(name: &str) -> Vec<Colour> {
    named_colours(name).take(GLOW_LENGTH).collect()
}

fn old_palette() -> Palette {
    Palette([Colour::new(OLD_COLOUR).unwrap(); PALETTE_SLOTS])
}

fn shown_by(palette: &Palette, owner: ColourOwner) -> Vec<Colour> {
    let mut probe = old_palette();
    probe
        .lay(&owner_sets(), owner, &[Colour::BLACK; PALETTE_SLOTS])
        .unwrap();
    palette
        .0
        .iter()
        .zip(probe.0)
        .filter(|&(_, probed)| probed == Colour::BLACK)
        .map(|(&colour, _)| colour)
        .collect()
}

fn layered(owner: ColourOwner, layers: &[String]) -> Vec<Colour> {
    let mut palette = old_palette();
    let sets = owner_sets();
    for name in layers.iter().filter(|name| *name != OLD) {
        let laid = if GLOWS.contains(&name.as_str()) {
            glow(name)
        } else {
            colours(name).0.to_vec()
        };
        palette.lay(&sets, owner, &laid).unwrap();
    }
    shown_by(&palette, owner)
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
    let Some(&(_, picture)) = CELL_SETS.iter().find(|(named, _)| *named == name) else {
        panic!("unknown cells {name}")
    };
    picture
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

const ROOMS: [(&str, u16); 22] = [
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
    ("BadOwner", 20),
    ("BadGlow", 21),
    ("Hazy", 22),
];
const DOORWAYS: [(&str, u16); 7] = [
    ("IntoShaft", 1),
    ("FromVault", 2),
    ("IntoVast", 3),
    ("IntoAttic", 4),
    ("IntoCellar", 5),
    ("Nowhere", 6),
    ("IntoHazy", 7),
];
const SPECIES: [(&str, u16); 8] = [
    ("Drone", 1),
    ("Vent", 2),
    ("Hatch", 3),
    ("Lamp", 4),
    ("Crawler", 5),
    ("Ghost", 6),
    ("Wisp", 7),
    ("Flare", 8),
];
const ACTOR_OWNERS: [(&str, u8); 9] = [
    ("DroneOwner", D_SET),
    ("VentOwner", V_SET),
    ("HatchOwner", V_SET),
    ("LampOwner", L_SET),
    ("GhostOwner", L_SET),
    ("CrawlerOwner", L_SET),
    ("WispOwner", L_SET),
    ("MixedDroneOwner", SUIT_SET),
    ("FlareOwner", L_SET),
];
const STRAY_OWNER: &str = "StrayOwner";
const FLASHING_SET: u8 = 0;
const D_SET: u8 = 1;
const L_SET: u8 = 2;
const V_SET: u8 = 3;
const SUIT_SET: u8 = 4;
const COMMON_SET: u8 = 5;
const BEAM_SET: u8 = 6;

fn owner(name: &str) -> ColourOwner {
    let number = match ACTOR_OWNERS.iter().position(|(listed, _)| *listed == name) {
        Some(number) => number,
        None if name == STRAY_OWNER => ACTOR_OWNERS.len(),
        None => panic!("unknown owner {name}"),
    };
    ColourOwner::Actor(ActorOwner(u16::try_from(number).unwrap()))
}

fn owner_sets() -> OwnerSets {
    let set = |number| SpriteSet::new(number).unwrap();
    OwnerSets {
        beam: set(BEAM_SET),
        suit: set(SUIT_SET),
        flashing: set(FLASHING_SET),
        common: set(COMMON_SET),
        actors_by_number: ACTOR_OWNERS
            .iter()
            .map(|&(_, number)| ActorSet::Sprite(set(number)))
            .collect(),
    }
}

const FAMILY_TILE_ROW: usize = 1;
const FAMILY_SPRITE_ROW: usize = 9;

fn fixture_colours<const N: usize>(first: u16) -> [Colour; N] {
    core::array::from_fn(|index| {
        let bits = first.strict_add(u16::try_from(index).unwrap());
        Colour::new(bits).unwrap()
    })
}

fn family_reply_fixture(
    sets: &mut OwnerSets,
    palettes: &mut Palettes,
    reply_set: FamilyReplySet,
) -> ColourRun {
    let (current, _) = palettes.current.0.as_chunks_mut::<ROW_COLOURS>();
    current[FAMILY_TILE_ROW] = fixture_colours(11_000);
    current[FAMILY_SPRITE_ROW] = fixture_colours(12_000);
    let (target, _) = palettes.target.0.as_chunks_mut::<ROW_COLOURS>();
    target[FAMILY_TILE_ROW] = fixture_colours(13_000);
    target[FAMILY_SPRITE_ROW] = fixture_colours(13_100);

    let owner = ActorOwner(u16::try_from(sets.actors_by_number.len()).unwrap());
    sets.actors_by_number.push(match reply_set {
        FamilyReplySet::Tile => ActorSet::Tile(TileSet::new(D_SET).unwrap()),
        FamilyReplySet::Sprite => ActorSet::Sprite(SpriteSet::new(D_SET).unwrap()),
    });
    ColourRun {
        over: ColourOwner::Actor(owner),
        colours: fixture_colours::<3>(16_001).to_vec(),
    }
}

const STEEL: TilesetId = TilesetId(1);
const RUST: TilesetId = TilesetId(2);
const GLASS: TilesetId = TilesetId(3);
const VERSIONS: [&str; 3] = ["Escape", "Back", "Mixed"];
const USUAL: &str = "Calm";
const DOOR_TOP: [u16; 2] = [31, 8];

fn named(table: &[(&str, u16)], name: &str) -> u16 {
    let Some(&(_, number)) = table.iter().find(|(listed, _)| *listed == name) else {
        panic!("unknown name {name}")
    };
    number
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
        "Flare" => ActorFamily::Ceres(CeresEntry::Door(DoorEntry::RidleyDoor)),
        other => ActorFamily::Other(species(other)),
    }
}

fn family_name(family: ActorFamily) -> &'static str {
    ["Vent", "Drone", "Hatch", "Lamp", "Crawler", "Wisp", "Flare"]
        .into_iter()
        .find(|&name| self::family(name) == family)
        .unwrap()
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

fn species_rows(list: &[(&str, &str)]) -> Vec<SpeciesRow> {
    list.iter()
        .map(|&(name, owner_name)| SpeciesRow {
            species: species(name),
            owner: owner(owner_name),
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
        screens: ScreensAtStart::Preset(Vec::from([ScreenKind::Open, ScreenKind::Closed])),
        placements: Vec::new(),
        tileset: STEEL,
        patches: Vec::new(),
        species: species_rows(&[("Drone", "DroneOwner")]),
        population: population(&["Drone"]),
        setup: VersionSetup::Nothing,
        haze: HazePlacement::None,
        music: room_music(NONE, NONE),
    }
}

const NONE: &str = "None";
const SILENCE: &str = "Silence";

fn room_music(set: &str, track: &str) -> RoomMusic {
    RoomMusic {
        set: Some(set)
            .filter(|&set| set != NONE)
            .map(|set| MusicSet::new(Cow::Owned(set.to_owned()))),
        track: match track {
            NONE => None,
            SILENCE => Some(MusicHeard::Silence),
            named => Some(MusicHeard::Track(MusicTrack::new(Cow::Owned(
                named.to_owned(),
            )))),
        },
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
        screens: ScreensAtStart::Table(escape_screens()),
        placements: Vec::from([
            Placement::Scroll {
                cell: cell([3, 4]),
                changes: Vec::new(),
            },
            Placement::StandIn {
                cell: cell(DOOR_TOP),
                way: StandInWay::Across,
                reach: -1,
            },
        ]),
        tileset: RUST,
        species: species_rows(&[
            ("Drone", "DroneOwner"),
            ("Vent", "VentOwner"),
            ("Lamp", "LampOwner"),
        ]),
        population: population(&["Vent", "Vent", "Drone", "Lamp"]),
        setup: VersionSetup::Shaft {
            version: ShaftVersion::Escape,
            door_top: cell(DOOR_TOP),
        },
        music: room_music("Lair", "Fight"),
        ..calm("EscapeCells")
    }
}

fn mixed() -> VersionPlan {
    VersionPlan {
        species: species_rows(&[
            ("Vent", "VentOwner"),
            ("Hatch", "HatchOwner"),
            ("Drone", "MixedDroneOwner"),
        ]),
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
        versions: Vec::from([
            ConditionalVersion {
                condition: defeated_condition(),
                plan: escape(),
            },
            ConditionalVersion {
                condition: Condition::EnteredBy(doorway("FromVault")),
                plan: VersionPlan {
                    music: room_music(NONE, SILENCE),
                    ..calm("BackCells")
                },
            },
            ConditionalVersion {
                condition: Condition::Has(Item::MorphBall),
                plan: mixed(),
            },
        ]),
        usual: calm("CalmCells"),
        start_places: Vec::from([
            place(Some("FromVault")),
            place(None),
            place(Some("IntoShaft")),
            place(Some("IntoCellar")),
        ]),
    }
}

fn faulty(usual: VersionPlan) -> RoomPlan {
    RoomPlan {
        versions: Vec::new(),
        usual,
        start_places: Vec::from([place(None)]),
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
        flag: RoomMarkFlag::Clear,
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
    Vec::from([DoorExit {
        key: DoorPlace(0),
        exit: DoorLeads::ToAnotherRoom(doorway("IntoCellar")),
    }])
}

fn slope(at: [u16; 2], shape: u16) -> PackedSlopes {
    PackedSlopes(Vec::from([PackedSlope {
        at: cell(at),
        shape: ShapeNumber(shape),
        flip: Flip::None,
        flag: false.into(),
    }]))
}

fn stand_in(at: [u16; 2]) -> Vec<Placement> {
    Vec::from([Placement::StandIn {
        cell: cell(at),
        way: StandInWay::Across,
        reach: -1,
    }])
}

fn door_faults() -> Vec<(&'static str, RoomPlan)> {
    Vec::from([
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
    ])
}

fn slope_faults() -> Vec<(&'static str, RoomPlan)> {
    Vec::from([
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
                    screens: ScreensAtStart::Preset(Vec::new()),
                    ..calm("CalmCells")
                })
            },
        ),
        (
            "BadAnswer",
            faulty(VersionPlan {
                species: species_rows(&[("Wisp", "WispOwner")]),
                population: population(&["Wisp"]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadOwner",
            faulty(VersionPlan {
                species: species_rows(&[("Drone", STRAY_OWNER)]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadGlow",
            faulty(VersionPlan {
                species: species_rows(&[("Flare", "FlareOwner")]),
                population: population(&["Flare"]),
                ..calm("CalmCells")
            }),
        ),
    ])
}

fn bad_rooms() -> Vec<(&'static str, RoomPlan)> {
    let vast_screens = Vec::from_iter(std::iter::repeat_n(ScreenKind::Open, 56));
    Vec::from([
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
                species: species_rows(&[("Ghost", "GhostOwner")]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadScreens",
            faulty(VersionPlan {
                screens: ScreensAtStart::Preset(Vec::from([ScreenKind::Open])),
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
                    doors: Vec::from([DoorExit {
                        key: DoorPlace(1),
                        exit: DoorLeads::ToAnotherRoom(doorway("FromVault")),
                    }]),
                },
                ..calm("CalmCells")
            }),
        ),
        (
            "Vast",
            RoomPlan {
                size: Pair { x: 8, y: 7 },
                ..faulty(VersionPlan {
                    screens: ScreensAtStart::Preset(vast_screens),
                    ..calm("CalmCells")
                })
            },
        ),
        (
            "BadPart",
            faulty(VersionPlan {
                placements: Vec::from([Placement::OtherPart]),
                ..calm("CalmCells")
            }),
        ),
        (
            "BadFamily",
            faulty(VersionPlan {
                species: species_rows(&[("Crawler", "CrawlerOwner")]),
                population: population(&["Crawler"]),
                ..calm("CalmCells")
            }),
        ),
    ])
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
        items_dark: rooms::doors::ItemVisibility::Visible,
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
    LoaderPlans {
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
                    colours: tile_colours("Steel"),
                },
            ),
            (
                RUST,
                Tileset {
                    colours: tile_colours("Rust"),
                },
            ),
        ]),
        species: SPECIES
            .iter()
            .filter(|(name, _)| *name != "Ghost")
            .map(|&(name, id)| (Species(id), colours(&format!("{name}Colours"))))
            .collect(),
        her: HerColours {
            beams: Vec::from([BeamColours {
                switched_on: set_of([Beam::Wave]),
                colours: colours("WaveBeam"),
            }]),
            suits: EachSuitColours {
                power: colours("PowerSuit"),
                varia: colours("VariaSuit"),
                gravity: colours("GravitySuit"),
            },
            flashing: colours("Flash"),
            common: colours("Common"),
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
    .prepare()
}

fn sealed_setup(seal_top: Option<[u16; 2]>) -> VersionSetup {
    let Some(top) = seal_top else {
        return VersionSetup::Nothing;
    };
    VersionSetup::Shaft {
        version: ShaftVersion::Escape,
        door_top: cell(top),
    }
}

fn with_hazy(content: &LoaderContent, setup: &HazeSetupRecord) -> LoaderContent {
    let mut plans = (**content).clone();
    let hazy = faulty(VersionPlan {
        setup: sealed_setup(setup.seal_top),
        haze: setup.places_haze,
        ..calm("CalmCells")
    });
    plans.rooms.insert(room_id("Hazy"), hazy);
    plans
        .doorways
        .insert(doorway("IntoHazy"), doorway_plan("Hazy", DoorRule::Nothing));
    plans.prepare()
}

const FIRST_RANDOM: u16 = 19;
const BASE_SPLIT: ViewSplit = ViewSplit::HudAbove(ScreenLines(20));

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
    music: RoomMusic,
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
            music: &mut self.music,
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
        music: room_music(OLD, OLD),
        palettes: Palettes {
            current: old_palette(),
            target: old_palette(),
        },
        view: RoomView {
            split: BASE_SPLIT,
            ..SHAFT_ENTRY_VIEW
        },
        camera: camera::Room::new(
            Vec::from_iter(std::iter::repeat_n(ScreenKind::Short, SCREEN_COUNT)),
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

fn beams_of(beams: Option<&[Beam]>) -> Set<Beam> {
    let Some(beams) = beams else {
        return set_of([Beam::Wave]);
    };
    members(beams.iter().copied())
}

fn run_of(before: &Before) -> Progress {
    let mut run = Progress::default();
    run.inventory.beams_switched_on = beams_of(before.beams.as_deref());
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
    completion: Option<RoomLoadCompletion>,
}

struct Outcome {
    owners: Owners,
    seen: Seen,
}

fn work_starts(starts: Option<u16>) -> PopulationWorkStarts {
    let Some(starts) = starts else {
        return Phase::POPULATION_WORK_STARTS;
    };
    PopulationWorkStarts::new(starts).expect("1 to 65,535 work starts")
}

fn start_request(before: &Before) -> RoomLoadRequest {
    if let Some(start) = before.start {
        return RoomLoadRequest::Named(start);
    }
    RoomLoadRequest::Into {
        room: room_id(before.room.as_deref().unwrap()),
        entrance: match before.entrance.clone().unwrap() {
            EntranceRecord::Doorway(name) => Entrance::Doorway(doorway(&name)),
            EntranceRecord::Place { place } => Entrance::Place(StartPlace(place)),
        },
    }
}

fn load_of(before: &Before) -> RoomLoad {
    match before.kind {
        KindName::Passage => RoomLoad::Passage {
            doorway: doorway(before.doorway.as_deref().unwrap()),
            work_starts: work_starts(before.population_work_starts),
        },
        KindName::Start => RoomLoad::Start {
            request: start_request(before),
            preface: preface(before.preface.as_deref().unwrap()),
        },
        KindName::Flashback => panic!("a flashback is a load of its own"),
    }
}

fn destination(outcome: &Outcome) -> Option<RoomVersion> {
    outcome.seen.events.iter().find_map(|event| {
        let RoomLoadEvent::RoomBuilt(destination) = event else {
            return None;
        };
        Some(*destination)
    })
}

fn plan_of(content: &LoaderContent, destination: Option<RoomVersion>) -> &VersionPlan {
    let destination = destination.unwrap();
    content.rooms[&destination.room]
        .version(destination.version)
        .unwrap()
}

fn placement_request(text: &str) -> MusicRequest {
    let Some((change, delay)) = text.split_once(' ') else {
        panic!("a request is its change and its delay: {text}")
    };
    let named = |kind: &str| {
        change
            .strip_prefix(kind)
            .and_then(|rest| rest.strip_prefix('('))
            .and_then(|rest| rest.strip_suffix(')'))
            .map(|name| Cow::Owned(name.to_owned()))
    };
    let change = if change == SILENCE {
        MusicChange::Silence
    } else if let Some(set) = named("Set") {
        MusicChange::Set(MusicSet::new(set))
    } else if let Some(track) = named("Track") {
        MusicChange::Track(MusicTrack::new(track))
    } else {
        panic!("an unknown change: {change}")
    };
    let delay = match delay
        .strip_prefix("After(")
        .and_then(|rest| rest.strip_suffix(')'))
    {
        None if delay == "Usual" => MusicDelay::Usual,
        Some(passes) => MusicDelay::After(
            MusicPasses::new(passes.parse().expect("passes are a number"))
                .expect("passes in range"),
        ),
        None => panic!("a delay is Usual or After(n): {delay}"),
    };
    MusicRequest { change, delay }
}

fn placement_requests(texts: Option<&[String]>) -> Vec<MusicRequest> {
    texts
        .unwrap_or_default()
        .iter()
        .map(|text| placement_request(text))
        .collect()
}

fn glow_run(name: &str) -> Option<ColourRun> {
    let glow_name = format!("{name}Glow");
    if !GLOWS.contains(&glow_name.as_str()) {
        return None;
    }
    let over = if name == "Flare" {
        owner(STRAY_OWNER)
    } else {
        owner(&format!("{name}Owner"))
    };
    Some(ColourRun {
        over,
        colours: glow(&glow_name),
    })
}

fn families_answer(population: &Population, music: Vec<MusicRequest>) -> FamiliesAnswer {
    let mut draws = 0;
    let mut colours = Vec::new();
    for entry in &population.entries {
        let name = family_name(entry.family);
        match name {
            "Wisp" => return FamiliesAnswer::Unsupported,
            "Vent" => draws = u16::saturating_add(draws, 1),
            _ => {}
        }
        colours.extend(glow_run(name));
    }
    FamiliesAnswer::Reply(PopulationReply {
        colours,
        draws,
        music,
    })
}

fn run(vector: &Vector, content: &LoaderContent) -> Outcome {
    let before = &vector.before;
    let mut outcome = Outcome {
        owners: owners(),
        seen: Seen::default(),
    };
    if before.kind == KindName::Flashback {
        let mut load = FlashbackLoad::new(before.flashback.unwrap());
        let owners = &mut outcome.owners;
        owners.intro_grid = load
            .turn(&content.flashbacks, &mut owners.intro_her)
            .expect("a flashback opens its grid");
        assert_eq!(load.done, FlashbackLoadProgress::Placed);
        return outcome;
    }
    let mut sets = owner_sets();
    let family_reply = before
        .family_reply_set
        .map(|set| family_reply_fixture(&mut sets, &mut outcome.owners.palettes, set));
    let run = run_of(before);
    let turn = LoadTurn {
        load: load_of(before),
        content,
        owner_sets: &sets,
        run: &run,
    };
    let music = placement_requests(before.family_placement_requests.as_deref());
    let haze_colour = rooms::ceres_setup::haze_colour(CeresDefeat::MainBoss.outcome(&run.defeated));
    match turn.run(&mut outcome.owners.play_room(), haze_colour, |population| {
        if let Some(reply) = family_reply {
            assert!(
                matches!(population.entries.as_slice(), [entry] if entry.family == family("Drone")),
                "{}: expected one Drone in the family request",
                vector.id
            );
            return FamiliesAnswer::Reply(PopulationReply {
                colours: vec![reply],
                draws: 0,
                music,
            });
        }
        families_answer(population, music)
    }) {
        Ok(RoomLoadOutput { events, completion }) => {
            outcome.seen.events = events;
            outcome.seen.completion = completion;
        }
        Err(refusal) => outcome.seen.refused = Some(refusal),
    }
    outcome
}

const ALL_PARTS: [&str; 10] = [
    "RoomLoadAsksMusic",
    "RoomLoadChoosesVersion",
    "RoomLoadColours",
    "RoomLoadFetchesTiles",
    "RoomLoadLaysOutCells",
    "RoomLoadLetsGo",
    "RoomLoadMapsRoom",
    "RoomLoadPlacesActors",
    "RoomLoadResetsView",
    "RoomLoadSetsUp",
];

fn done(outcome: &Outcome) -> Vec<String> {
    let parts: &[&str] = match destination(outcome) {
        Some(_) => &ALL_PARTS,
        None => &[],
    };
    parts.iter().map(|&part| part.to_owned()).collect()
}

fn version_name(outcome: &Outcome) -> String {
    match destination(outcome).map(|destination| destination.version) {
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
    let Some((name, _)) = CELL_SETS
        .iter()
        .find(|(_, picture)| looks.iter().all(|look| look == picture))
    else {
        return format!("{looks:?}");
    };
    (*name).to_owned()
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

fn colours_now(
    palette: &Palette,
    expected: &ColoursRecord,
    plan: Option<&VersionPlan>,
) -> Vec<(String, String, String)> {
    let owners = match expected {
        ColoursRecord::Listed(owners) => owners,
        ColoursRecord::Named(name) => {
            assert_eq!(name, OLD);
            return Vec::from([(
                "every set".to_owned(),
                format!("{:?}", old_palette().0),
                format!("{:?}", palette.0),
            )]);
        }
    };
    owners
        .iter()
        .map(|(key, record)| {
            let layers = match record {
                RowRecord::One(name) => core::slice::from_ref(name),
                RowRecord::Layers(layers) => layers.as_slice(),
            };
            let owner_of = match key.as_str() {
                "tiles" => ColourOwner::Tiles,
                "beam" => ColourOwner::Beam,
                "suit" => ColourOwner::Suit,
                "flashing" => ColourOwner::Flashing,
                "common" => ColourOwner::Common,
                species_name => species_owner(plan, species_name),
            };
            let wanted = if owner_of == ColourOwner::Tiles {
                tiles_expected(&layers[0])
            } else {
                layered(owner_of, layers)
            };
            (
                key.clone(),
                format!("{wanted:?}"),
                format!("{:?}", shown_by(palette, owner_of)),
            )
        })
        .collect()
}

fn tiles_expected(name: &str) -> Vec<Colour> {
    if name == OLD {
        return shown_by(&old_palette(), ColourOwner::Tiles);
    }
    tile_colours(name).set_after_set()
}

fn species_owner(plan: Option<&VersionPlan>, name: &str) -> ColourOwner {
    let Some(listed) = plan
        .expect("a chosen version names its species")
        .species
        .iter()
        .find(|listed| listed.species == species(name))
    else {
        panic!("{name} is not in the version's species list")
    };
    listed.owner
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
    check_music(vector, outcome, &mut found);
    check_colours(&vector.after, outcome, content, &mut found);
    check_haze(&vector.after, outcome, &mut found);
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

fn refused_name(refused: Option<RoomLoadRefusal>) -> String {
    let Some(refusal) = refused else {
        return "None".to_owned();
    };
    name_of(&format!("{refusal:?}"))
}

fn let_go_now(outcome: &Outcome) -> impl Iterator<Item = Belonging> + '_ {
    outcome.seen.events.iter().filter_map(|event| {
        let RoomLoadEvent::LetGo(belonging) = event else {
            return None;
        };
        Some(*belonging)
    })
}

fn check_progress(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    found.check(
        "refused",
        after.refused.as_deref().unwrap_or("None"),
        refused_name(outcome.seen.refused),
    );
    if let Some(version) = &after.version {
        found.check("version", version, version_name(outcome));
    }
    if let Some(expected) = &after.done {
        found.check(
            "done",
            format!("{expected:?}"),
            format!("{:?}", done(outcome)),
        );
    }
    if let Some(expected) = &after.let_go {
        found.check(
            "let_go",
            format!("{:?}", members(expected.iter().copied())),
            format!("{:?}", members(let_go_now(outcome))),
        );
    }
    if let Some(view) = &after.view {
        found.check(
            "view",
            format!("{} {}", bool::from(view.affine), view.split),
            format!(
                "{} {}",
                bool::from(play.view.affine),
                split_name(play.view.split)
            ),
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
        let run = plan_of(content, destination(outcome))
            .screens
            .kinds()
            .to_vec();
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
        let built = destination(outcome).is_some();
        found.check(
            "camera built",
            (camera.built == ExpectedCameraBuild::Built).to_string(),
            built.to_string(),
        );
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

fn old_actors(givings: &[&Population]) -> &'static str {
    if givings.is_empty() { "Kept" } else { "Gone" }
}

fn check_given_actors(actors: &ActorsRecord, outcome: &Outcome, found: &mut Found) {
    let givings = givings_now(outcome);
    if let Some(old) = &actors.old {
        found.check("actors old", old, old_actors(&givings));
    }
    if let Some(placed) = &actors.placed {
        let actual: Vec<&str> = givings
            .iter()
            .flat_map(|population| &population.entries)
            .map(|entry| family_name(entry.family))
            .collect();
        found.check(
            "actors placed",
            format!("{placed:?}"),
            format!("{actual:?}"),
        );
    }
    if let Some(given) = actors.given {
        found.check(
            "actors given",
            given.to_string(),
            (!givings.is_empty()).to_string(),
        );
    }
}

fn check_actors(after: &After, outcome: &Outcome, found: &mut Found) {
    if let Some(actors) = &after.actors {
        check_given_actors(actors, outcome, found);
    }
    if let Some(drawn_from) = after.drawn_from {
        let given: Vec<u16> = givings_now(outcome)
            .iter()
            .map(|population| population.random.0)
            .collect();
        found.check(
            "drawn_from",
            format!("{:?}", [drawn_from]),
            format!("{given:?}"),
        );
    }
    if let Some(random) = after.random {
        found.check(
            "random",
            random.to_string(),
            outcome.owners.random.number.0.to_string(),
        );
    }
}

fn check_music(vector: &Vector, outcome: &Outcome, found: &mut Found) {
    let after = &vector.after;
    if let Some(music) = &after.music {
        found.check(
            "music",
            format!("{:?}", room_music(&music.set, &music.track)),
            format!("{:?}", outcome.owners.music),
        );
    }
    if let Some(requests) = &after.placement_requests {
        let completion = RoomLoadCompletion {
            doorway: doorway(
                vector
                    .before
                    .doorway
                    .as_deref()
                    .expect("a passage's doorway"),
            ),
            placement_music: placement_requests(Some(requests)),
        };
        found.check(
            "placement_requests",
            format!("{:?}", Some(&completion)),
            format!("{:?}", outcome.seen.completion.as_ref()),
        );
    }
    let completes = vector.before.kind == KindName::Passage && outcome.seen.refused.is_none();
    found.check(
        "completion",
        if completes { "given" } else { "none" },
        match outcome.seen.completion {
            Some(_) => "given",
            None => "none",
        },
    );
}

fn check_colours(after: &After, outcome: &Outcome, content: &LoaderContent, found: &mut Found) {
    let chosen = destination(outcome).map(|built| plan_of(content, Some(built)));
    let palettes = &outcome.owners.palettes;
    for (name, record, palette) in [
        ("heading", &after.heading, &palettes.target),
        ("showing", &after.showing, &palettes.current),
    ] {
        let Some(record) = record else { continue };
        for (key, expected, actual) in colours_now(palette, record, chosen) {
            found.check(&format!("{name} {key}"), expected, actual);
        }
    }
    if let Some(rows) = &after.palette_rows {
        check_palette_rows(rows, palettes, found);
    }
}

fn check_palette_rows(rows: &PaletteRows, palettes: &Palettes, found: &mut Found) {
    let (target, _) = palettes.target.0.as_chunks::<ROW_COLOURS>();
    let (current, _) = palettes.current.0.as_chunks::<ROW_COLOURS>();
    for (field, expected, actual) in [
        ("target_tile", &rows.target_tile, &target[FAMILY_TILE_ROW]),
        (
            "target_sprite",
            &rows.target_sprite,
            &target[FAMILY_SPRITE_ROW],
        ),
        (
            "current_tile",
            &rows.current_tile,
            &current[FAMILY_TILE_ROW],
        ),
        (
            "current_sprite",
            &rows.current_sprite,
            &current[FAMILY_SPRITE_ROW],
        ),
    ] {
        for (index, (&expected, &actual)) in expected.iter().zip(actual).enumerate() {
            found.check(
                &format!("{field}[{index}]"),
                expected.to_string(),
                actual.bits().to_string(),
            );
        }
    }
}

fn haze_now(outcome: &Outcome) -> Vec<HazeColour> {
    outcome
        .seen
        .events
        .iter()
        .filter_map(|event| {
            let RoomLoadEvent::Haze(colour) = event else {
                return None;
            };
            Some(*colour)
        })
        .collect()
}

fn check_haze(after: &After, outcome: &Outcome, found: &mut Found) {
    if let Some(record) = &after.haze {
        let placed = haze_now(outcome);
        let expected: Vec<HazeColour> = record.expected().into_iter().collect();
        found.check("haze", format!("{expected:?}"), format!("{placed:?}"));
    }
}

fn vector_content<'c>(vector: &Vector, content: &'c LoaderContent) -> Cow<'c, LoaderContent> {
    if vector.before.family_reply_set.is_some() {
        let mut plans = (**content).clone();
        let steel = plans.tilesets.get_mut(&STEEL).unwrap();
        steel.colours.0[FAMILY_TILE_ROW] = RowColours(fixture_colours(14_000));
        plans
            .species
            .insert(species("Drone"), SeenColours(fixture_colours(15_000)));
        return Cow::Owned(plans.prepare());
    }
    let Some(setup) = &vector.before.haze_setup else {
        return Cow::Borrowed(content);
    };
    Cow::Owned(with_hazy(content, setup))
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
        assert!(
            ["constructed", "recorded"].contains(&vector.source.as_str()),
            "{}",
            vector.id
        );
        assert!(!vector.entries.is_empty(), "{}", vector.id);
        let content = vector_content(vector, &content);
        let outcome = run(vector, &content);
        let found = differences(vector, &outcome, &content);
        if !found.is_empty() {
            failures.push(format!("{}: {found:?}", vector.id));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn prepared_geometry_refuses_only_the_selected_version_in_load_order() {
    let mut vector = vectors()
        .into_iter()
        .find(|vector| vector.id == "RL-passage-whole")
        .unwrap();
    let mut plans = content().into_plans();
    let room = plans.rooms.get_mut(&room_id("Hall")).unwrap();
    room.versions[0].plan.screens = ScreensAtStart::Preset(Vec::new());
    let prepared = plans.prepare();
    assert_eq!(run(&vector, &prepared).seen.refused, None);

    let mut plans = prepared.into_plans();
    let room = plans.rooms.get_mut(&room_id("Hall")).unwrap();
    room.usual.population.extend(population(&["Crawler"]));
    let prepared = plans.prepare();
    assert_eq!(
        run(&vector, &prepared).seen.refused,
        Some(RoomLoadRefusal::FamilyNotTaken)
    );

    vector.before.beams = Some(vec![Beam::Ice]);
    assert_eq!(
        run(&vector, &prepared).seen.refused,
        Some(RoomLoadRefusal::NoBeamColours)
    );
    vector.before.defeated = Some(vec!["CeresRidley".to_owned()]);
    assert_eq!(
        run(&vector, &prepared).seen.refused,
        Some(RoomLoadRefusal::ScreensNotRoomSize)
    );

    let mut plans = prepared.into_plans();
    plans.rooms.get_mut(&room_id("Hall")).unwrap().versions[0]
        .plan
        .tileset = GLASS;
    assert_eq!(
        run(&vector, &plans.prepare()).seen.refused,
        Some(RoomLoadRefusal::UnknownTileset)
    );
}

#[test]
fn a_start_waits_for_its_preface_before_checking_its_request() {
    let content = content();
    let mut vector = vectors()
        .into_iter()
        .find(|vector| vector.id == "RL-start-waits")
        .unwrap();
    vector.before.start = Some(NamedStart::Elsewhere);
    let waiting = run(&vector, &content);
    assert_eq!(waiting.seen.refused, None);
    assert_eq!(waiting.seen.events, []);
    assert!(waiting.seen.completion.is_none());

    vector.before.preface = Some("Ready".to_owned());
    assert_eq!(
        run(&vector, &content).seen.refused,
        Some(RoomLoadRefusal::UnsupportedStart)
    );
}

#[test]
fn owners_sharing_a_set_show_the_colours_laid_last() {
    let sets = owner_sets();
    let mut palette = old_palette();
    let (vent, hatch) = (owner("VentOwner"), owner("HatchOwner"));
    palette.lay(&sets, vent, &colours("VentColours").0).unwrap();
    palette
        .lay(&sets, hatch, &colours("HatchColours").0)
        .unwrap();
    assert_eq!(shown_by(&palette, vent), colours("HatchColours").0);
    assert_eq!(shown_by(&palette, hatch), colours("HatchColours").0);
}

#[test]
fn a_lay_over_an_owner_with_no_set_lays_nothing() {
    let mut palette = old_palette();
    let stray = owner(STRAY_OWNER);
    assert!(
        palette
            .lay(&owner_sets(), stray, &glow("FlareGlow"))
            .is_err()
    );
    assert_eq!(palette, old_palette());
}
