#![cfg(test)]

mod placement_doors;
mod population_cuts;
mod screen_history;

use core::num::Wrapping;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt::Debug;

use actors::bosses::ridley::outcome::CeresDefeat;
use actors::vent::VentMount;
use actors::vent::puff::VentFacing;
use actors::{
    ActorFamily, ColourRun, Population, PopulationAnswer, PopulationEntry, PopulationReply, Species,
};
use camera::{Heights, ViewPosition};
use effects::haze::HazeColour;
use play::{Belonging, RoomEntry};
use render::{
    ActorOwner, ActorSet, Colour, ColourOwner, OwnerSets, PALETTE_SLOTS, Palette, Palettes,
    ROW_COLOURS, RowColours, SEEN_COLOURS, SeenColours, SpriteSet, TileColours, TileSet,
};
use rooms::doors::{DoorRule, Phase, RoomLoadCompletion, RoomMusic};
use rooms::intro_rooms::state::{CollisionGrid, DemoPad, GridSize, IntroActor, RoomStart};
use rooms::landing_load::{Bytes, LoadPhase, SpriteProgress};
use rooms::loader::{
    BeamColours, BeamPalettes, ConditionalVersion, DoorwayPlan, Entrance, FlashbackLoad,
    FlashbackLoadProgress, FlashbackRooms, HazePlacement, LoadCarry, LoadTurn, LoaderContent,
    LoaderPlans, NamedPlace, PopulationWorkStarts, ResolvedRoom, RoomId, RoomLoad, RoomParts,
    RoomPlan, RoomVersion, SamusColours, SpeciesRow, StartPlace, StartPlacePlan, Tileset,
    TilesetId, VersionPlan, VersionSetup,
};
use rooms::shaft_entry::door::{RoomSetup, ShaftVersion};
use rooms::shaft_entry::state::{DoorPlacement, RoomView, ScreenLines, ViewSplit};
use rooms::shaft_entry::view::{HUD_LINES, SHAFT_ENTRY_VIEW};
use rooms::{RoomLoadRefusal, RoomLoadRequest};
use serde::Deserialize;
use session::progress::{Condition, Inventory, Progress, Version};
use shared_random::{RandomNumber, RandomSequence};
use sound::{MusicHeard, MusicPlace, MusicRequest, MusicSet, MusicTrack, MusicTrackSelection};
use tilemap::{
    DoorExit, DoorExits, DoorLeads, PackedSlope, PackedSlopes, Place, Placement, Places, RoomCells,
    RoomContent, SCREEN_COUNT, Screens, ScreensAtStart, ScreensSize, SlopeShape, SlopeShapes,
};
use types::NamedStart;
use types::room_cell::{
    CellKind, DoorMark, DoorPlace, Mark, RoomCell, RoomMarkFlag, ShapeNumber, StandInWay,
};
use types::{
    Area, Beam, BossKind, Cell, DoorwayId, Flip, Item, Look, Pair, Picture, ScreenKind, Set, Side,
    set_of,
};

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
    defeated: Option<Vec<DefeatedBoss>>,
    items: Option<Vec<Item>>,
    beams: Option<Vec<Beam>>,
    suit: Option<Vec<Item>>,
    preface: Option<Preface>,
    haze_setup: Option<HazeSetupRecord>,
    population_work_starts: Option<u16>,
    family_placement_requests: Option<Vec<MusicRequest>>,
    family_reply_set: Option<FamilyReplySet>,
}

#[derive(Deserialize, Clone, Copy)]
enum FamilyReplySet {
    Tile,
    Sprite,
}

#[derive(Deserialize)]
enum DefeatedBoss {
    CeresRidley,
}

#[derive(Clone, Copy, Deserialize)]
enum Preface {
    Pending,
    Sprites,
    Ready,
}

impl Preface {
    const fn phase(self) -> LoadPhase {
        match self {
            Self::Pending => LoadPhase::Pending,
            Self::Sprites => LoadPhase::Sprites(SpriteProgress::new(Bytes(16), Bytes(0)).unwrap()),
            Self::Ready => LoadPhase::Ready,
        }
    }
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
    refused: Option<RefusalKind>,
    version: Option<VersionName>,
    done: Option<Vec<LoadPart>>,
    let_go: Option<Vec<Belonging>>,
    view: Option<ViewRecord>,
    cells: Option<CellPictures>,
    screens: Option<ScreensRecord>,
    screens_after_own: Option<ScreenKind>,
    camera: Option<CameraRecord>,
    placements: Option<Vec<PlacedAt>>,
    sealed: Option<Vec<[u16; 2]>>,
    kind_at: Option<KindAt>,
    door_placement: Option<DoorPlacementKind>,
    cap: Option<CapPlacement>,
    map: Option<MapRecord>,
    actors: Option<ActorsRecord>,
    drawn_from: Option<RandomNumber>,
    random: Option<RandomNumber>,
    pending_draws: Option<u16>,
    music: Option<MusicRecord>,
    heading: Option<ColoursRecord>,
    showing: Option<ColoursRecord>,
    palette_rows: Option<PaletteRows>,
    haze: Option<HazeRecord>,
    placement_requests: Option<Vec<MusicRequest>>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum RefusalKind {
    None,
    UnsupportedStart,
    UnknownDoorway,
    UnknownRoom,
    ForeignDoorway,
    UnknownStartPlace,
    UnknownVersion,
    UnknownTileset,
    UnknownSpecies,
    UnknownColourOwner,
    ScreenCountMismatch,
    CameraRoom,
    ScreensNotHeld,
    PlacementOutside,
    SlopeNotPlaced,
    DoorCellRefused,
    DoorlessExit,
    UnknownExitDoorway,
    NoBeamColours,
    PartNotTaken,
    FamilyNotTaken,
    FamilyUnsupported,
}

impl RefusalKind {
    fn of(refusal: RoomLoadRefusal) -> Self {
        match refusal {
            RoomLoadRefusal::UnsupportedStart => Self::UnsupportedStart,
            RoomLoadRefusal::UnknownDoorway => Self::UnknownDoorway,
            RoomLoadRefusal::UnknownRoom => Self::UnknownRoom,
            RoomLoadRefusal::ForeignDoorway => Self::ForeignDoorway,
            RoomLoadRefusal::UnknownStartPlace => Self::UnknownStartPlace,
            RoomLoadRefusal::UnknownVersion => Self::UnknownVersion,
            RoomLoadRefusal::UnknownTileset => Self::UnknownTileset,
            RoomLoadRefusal::UnknownSpecies => Self::UnknownSpecies,
            RoomLoadRefusal::UnknownColourOwner(_) => Self::UnknownColourOwner,
            RoomLoadRefusal::ScreenCountMismatch => Self::ScreenCountMismatch,
            RoomLoadRefusal::CameraRoom(_) => Self::CameraRoom,
            RoomLoadRefusal::ScreensNotHeld => Self::ScreensNotHeld,
            RoomLoadRefusal::PlacementOutside(_) => Self::PlacementOutside,
            RoomLoadRefusal::SlopeNotPlaced(_) => Self::SlopeNotPlaced,
            RoomLoadRefusal::DoorCellRefused(_) => Self::DoorCellRefused,
            RoomLoadRefusal::DoorlessExit => Self::DoorlessExit,
            RoomLoadRefusal::UnknownExitDoorway(_) => Self::UnknownExitDoorway,
            RoomLoadRefusal::NoBeamColours => Self::NoBeamColours,
            RoomLoadRefusal::PartNotTaken => Self::PartNotTaken,
            RoomLoadRefusal::FamilyNotTaken => Self::FamilyNotTaken,
            RoomLoadRefusal::FamilyUnsupported => Self::FamilyUnsupported,
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
enum VersionName {
    None,
    Calm,
    Escape,
    Back,
    Mixed,
}

impl VersionName {
    const fn version(self) -> Option<Version> {
        match self {
            Self::None => None,
            Self::Calm => Some(Version::Default),
            Self::Escape => Some(Version::Conditional(0)),
            Self::Back => Some(Version::Conditional(1)),
            Self::Mixed => Some(Version::Conditional(2)),
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum LoadPart {
    AsksMusic,
    ChoosesVersion,
    Colours,
    FetchesTiles,
    LaysOutCells,
    LetsGo,
    MapsRoom,
    PlacesActors,
    ResetsView,
    SetsUp,
}

#[derive(Deserialize)]
enum HazeRecord {
    Absent,
    #[serde(untagged)]
    Placed(HazeColour),
}

impl HazeRecord {
    fn expected(&self) -> Option<HazeColour> {
        match self {
            &Self::Placed(colour) => Some(colour),
            Self::Absent => None,
        }
    }
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct ViewRecord {
    affine: rooms::shaft_entry::state::AffineView,
    split: SplitKind,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum SplitKind {
    Unsplit,
    HudAbove,
    Split,
}

impl SplitKind {
    fn below(lines: ScreenLines) -> Self {
        if lines == HUD_LINES {
            Self::HudAbove
        } else {
            Self::Split
        }
    }
}

impl SplitKind {
    fn of(split: ViewSplit) -> Self {
        match split {
            ViewSplit::Unsplit => Self::Unsplit,
            ViewSplit::HudAbove(lines) => Self::below(lines),
        }
    }
}

#[derive(Deserialize)]
enum Prior {
    Old,
}

#[derive(Deserialize)]
enum ScreenTable {
    EscapeScreens,
}

#[derive(Deserialize)]
enum ScreenRemainder {
    Kept,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ScreensRecord {
    Named(Prior),
    Table {
        table: ScreenTable,
    },
    Own {
        own: Vec<ScreenKind>,
        rest: ScreenRemainder,
    },
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CameraRecord {
    size: [usize; 2],
    heights: [u16; 2],
    built: ExpectedCameraBuild,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum ExpectedCameraBuild {
    Prior,
    Built,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
enum PlacedAt {
    Scroll(Cell),
    StandIn(Cell),
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum DoorPlacementKind {
    None,
    Pending,
    Absent,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum CapPlacement {
    Absent,
    Placed,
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
    old: Option<OldActors>,
    placed: Option<Vec<FamilyName>>,
    given: Option<PopulationDelivery>,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum OldActors {
    Kept,
    Gone,
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
enum PopulationDelivery {
    Pending,
    Given,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ColoursRecord {
    Named(Prior),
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

fn named_colours<const N: usize>(name: &str) -> [Colour; N] {
    let found = NAMED_COLOURS.iter().position(|&named| named == name);
    assert_ne!(found, None, "unknown colours {name}");
    let base = found
        .expect("the colours are named")
        .strict_add(1)
        .strict_mul(ROW_COLOURS);
    fixture_colours(u16::try_from(base).unwrap())
}

fn colours(name: &str) -> SeenColours {
    SeenColours(named_colours(name))
}

fn tile_colours(tileset: &str) -> TileColours {
    TileColours(core::array::from_fn(|i| {
        RowColours(named_colours(&format!("{tileset}{i}")))
    }))
}

fn glow(name: &str) -> Vec<Colour> {
    named_colours::<GLOW_LENGTH>(name).to_vec()
}

fn old_palette() -> Palette {
    Palette(std::array::repeat(Colour::new(OLD_COLOUR).unwrap()))
}

fn shown_by(palette: &Palette, owner: ColourOwner) -> Vec<Colour> {
    let mut probe = old_palette();
    let black: [Colour; PALETTE_SLOTS] = std::array::repeat(Colour::BLACK);
    probe.lay(&owner_sets(), owner, &black).unwrap();
    let Palette(colours) = palette;
    let Palette(probe_colours) = probe;
    colours
        .iter()
        .copied()
        .zip(probe_colours.iter().copied())
        .filter(|&(_, probed)| probed == Colour::BLACK)
        .map(|(colour, _)| colour)
        .collect()
}

fn layered(owner: ColourOwner, layers: &[String]) -> Vec<Colour> {
    let mut palette = old_palette();
    let sets = owner_sets();
    for name in layers.iter().filter(|&name| name != OLD) {
        let laid = if GLOWS.contains(&name.as_str()) {
            glow(name)
        } else {
            let SeenColours(seen) = colours(name);
            seen.to_vec()
        };
        palette.lay(&sets, owner, &laid).unwrap();
    }
    shown_by(&palette, owner)
}

const COLUMNS: u8 = 32;
const ROWS: u16 = 16;
#[derive(Clone, Copy, Deserialize)]
enum CellPictures {
    Old,
    CalmCells,
    BackCells,
    EscapeCells,
    MixedCells,
    Fight,
    Discovery,
}

impl CellPictures {
    const fn index(self) -> u16 {
        match self {
            Self::Old => 100,
            Self::CalmCells => 101,
            Self::BackCells => 102,
            Self::EscapeCells => 103,
            Self::MixedCells => 104,
            Self::Fight => FIGHT_PICTURE,
            Self::Discovery => DISCOVERY_PICTURE,
        }
    }
}

fn cells(name: CellPictures) -> RoomCells {
    let picture = Picture::new(name.index()).unwrap();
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

struct NamedNumber {
    name: &'static str,
    number: u16,
}

struct NamedSet {
    name: &'static str,
    number: u8,
}

const ROOMS: &[NamedNumber; 22] = &[
    NamedNumber {
        name: "Hall",
        number: 1,
    },
    NamedNumber {
        name: "BadTiles",
        number: 2,
    },
    NamedNumber {
        name: "BadSpecies",
        number: 3,
    },
    NamedNumber {
        name: "BadScreens",
        number: 4,
    },
    NamedNumber {
        name: "BadPlace",
        number: 5,
    },
    NamedNumber {
        name: "BadExit",
        number: 6,
    },
    NamedNumber {
        name: "Vast",
        number: 7,
    },
    NamedNumber {
        name: "BadPart",
        number: 8,
    },
    NamedNumber {
        name: "BadFamily",
        number: 9,
    },
    NamedNumber {
        name: "Attic",
        number: 10,
    },
    NamedNumber {
        name: "Flat",
        number: 11,
    },
    NamedNumber {
        name: "BadSlope",
        number: 12,
    },
    NamedNumber {
        name: "FarSlope",
        number: 13,
    },
    NamedNumber {
        name: "MarklessDoor",
        number: 14,
    },
    NamedNumber {
        name: "UnlistedDoor",
        number: 15,
    },
    NamedNumber {
        name: "ExitNowhere",
        number: 16,
    },
    NamedNumber {
        name: "BadAnswer",
        number: 17,
    },
    NamedNumber {
        name: "FarBoth",
        number: 18,
    },
    NamedNumber {
        name: "MixedDoors",
        number: 19,
    },
    NamedNumber {
        name: "BadOwner",
        number: 20,
    },
    NamedNumber {
        name: "BadGlow",
        number: 21,
    },
    NamedNumber {
        name: "Hazy",
        number: 22,
    },
];
const DOORWAYS: &[NamedNumber; 7] = &[
    NamedNumber {
        name: "IntoShaft",
        number: 1,
    },
    NamedNumber {
        name: "FromVault",
        number: 2,
    },
    NamedNumber {
        name: "IntoVast",
        number: 3,
    },
    NamedNumber {
        name: "IntoAttic",
        number: 4,
    },
    NamedNumber {
        name: "IntoCellar",
        number: 5,
    },
    NamedNumber {
        name: "Nowhere",
        number: 6,
    },
    NamedNumber {
        name: "IntoHazy",
        number: 7,
    },
];
const SPECIES: &[NamedNumber; 8] = &[
    NamedNumber {
        name: "Drone",
        number: 1,
    },
    NamedNumber {
        name: "Vent",
        number: 2,
    },
    NamedNumber {
        name: "Hatch",
        number: 3,
    },
    NamedNumber {
        name: "Lamp",
        number: 4,
    },
    NamedNumber {
        name: "Crawler",
        number: 5,
    },
    NamedNumber {
        name: "Ghost",
        number: 6,
    },
    NamedNumber {
        name: "Wisp",
        number: 7,
    },
    NamedNumber {
        name: "Flare",
        number: 8,
    },
];
const ACTOR_OWNERS: &[NamedSet; 9] = &[
    NamedSet {
        name: "DroneOwner",
        number: D_SET,
    },
    NamedSet {
        name: "VentOwner",
        number: V_SET,
    },
    NamedSet {
        name: "HatchOwner",
        number: V_SET,
    },
    NamedSet {
        name: "LampOwner",
        number: L_SET,
    },
    NamedSet {
        name: "GhostOwner",
        number: L_SET,
    },
    NamedSet {
        name: "CrawlerOwner",
        number: L_SET,
    },
    NamedSet {
        name: "WispOwner",
        number: L_SET,
    },
    NamedSet {
        name: "MixedDroneOwner",
        number: SUIT_SET,
    },
    NamedSet {
        name: "FlareOwner",
        number: L_SET,
    },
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
    let number = match ACTOR_OWNERS.iter().position(|row| row.name == name) {
        Some(number) => number,
        None => {
            assert_eq!(name, STRAY_OWNER, "unknown owner {name}");
            ACTOR_OWNERS.len()
        }
    };
    ColourOwner::Actor(ActorOwner(u16::try_from(number).unwrap()))
}

fn owner_sets() -> OwnerSets {
    fixture_owner_sets(None)
}

fn sprite_set(number: u8) -> SpriteSet {
    SpriteSet::new(number).unwrap()
}

fn fixture_owner_sets(reply: Option<FamilyReplySet>) -> OwnerSets {
    OwnerSets {
        beam: sprite_set(BEAM_SET),
        suit: sprite_set(SUIT_SET),
        flashing: sprite_set(FLASHING_SET),
        common: sprite_set(COMMON_SET),
        actors_by_number: ACTOR_OWNERS
            .iter()
            .map(|row| ActorSet::Sprite(sprite_set(row.number)))
            .chain(reply.map(FamilyReplySet::actor_set))
            .map(Some)
            .collect(),
    }
}

const FAMILY_TILE_ROW: usize = 1;
const FAMILY_SPRITE_ROW: usize = 9;

fn fixture_colours<const N: usize>(first: u16) -> [Colour; N] {
    core::array::from_fn(|offset| fixture_colour(first, offset))
}

fn fixture_colour(first: u16, offset: usize) -> Colour {
    let bits = first.strict_add(u16::try_from(offset).unwrap());
    Colour::new(bits).unwrap()
}

struct FamilyPaletteRows {
    tile_first: u16,
    sprite_first: u16,
}

impl FamilyPaletteRows {
    fn palette(self) -> Palette {
        let old = Colour::new(OLD_COLOUR).unwrap();
        Palette(core::array::from_fn(|slot| match slot / ROW_COLOURS {
            FAMILY_TILE_ROW => fixture_colour(self.tile_first, slot % ROW_COLOURS),
            FAMILY_SPRITE_ROW => fixture_colour(self.sprite_first, slot % ROW_COLOURS),
            _ => old,
        }))
    }
}

impl FamilyReplySet {
    fn actor_set(self) -> ActorSet {
        match self {
            Self::Tile => ActorSet::Tile(TileSet::new(D_SET).unwrap()),
            Self::Sprite => ActorSet::Sprite(SpriteSet::new(D_SET).unwrap()),
        }
    }
}

fn held_palettes() -> Palettes {
    Palettes {
        current: old_palette(),
        target: old_palette(),
    }
}

struct RoomLoadFixture {
    owners: Owners,
    family_reply: Option<ColourRun<ColourOwner>>,
}

impl RoomLoadFixture {
    fn new(reply: Option<FamilyReplySet>) -> Self {
        let palettes = match reply {
            Some(_) => Self::family_palettes(),
            None => held_palettes(),
        };
        Self {
            owners: owners_with_palettes(palettes),
            family_reply: reply.map(|_| ColourRun {
                over: ColourOwner::Actor(ActorOwner(u16::try_from(ACTOR_OWNERS.len()).unwrap())),
                colours: fixture_colours::<3>(16_001).to_vec(),
            }),
        }
    }

    fn family_palettes() -> Palettes {
        Palettes {
            current: FamilyPaletteRows {
                tile_first: 11_000,
                sprite_first: 12_000,
            }
            .palette(),
            target: FamilyPaletteRows {
                tile_first: 13_000,
                sprite_first: 13_100,
            }
            .palette(),
        }
    }
}

const STEEL: TilesetId = TilesetId(1);
const RUST: TilesetId = TilesetId(2);
const GLASS: TilesetId = TilesetId(3);
const DOOR_TOP: [u16; 2] = [31, 8];

fn named_number(table: &[NamedNumber], name: &str) -> u16 {
    let found = table
        .iter()
        .find(|row| row.name == name)
        .map(|row| row.number);
    assert_ne!(found, None, "unknown name {name}");
    found.expect("the name is in the table")
}

fn room_id(name: &str) -> RoomId {
    RoomId(named_number(ROOMS, name))
}

fn doorway(name: &str) -> DoorwayId {
    DoorwayId(named_number(DOORWAYS, name))
}

fn species(name: &str) -> Species {
    Species(named_number(SPECIES, name))
}

#[derive(Clone, Copy, Deserialize)]
enum FamilyName {
    Vent,
    Drone,
    Hatch,
    Lamp,
    Crawler,
    Wisp,
    Flare,
}

impl FamilyName {
    fn family(self) -> ActorFamily {
        match self {
            Self::Vent => ActorFamily::Vent(VentMount::Facing(VentFacing::Up)),
            Self::Drone => ActorFamily::Door(Side::Left),
            Self::Hatch => ActorFamily::Door(Side::Right),
            Self::Lamp => ActorFamily::ShaftDoor,
            Self::Crawler => ActorFamily::Other {
                species: species("Crawler"),
                parameters: [0, 0],
            },
            Self::Wisp => ActorFamily::Vent(VentMount::ShaftLeft),
            Self::Flare => ActorFamily::RidleyDoor,
        }
    }

    fn of(family: ActorFamily) -> Self {
        [
            Self::Vent,
            Self::Drone,
            Self::Hatch,
            Self::Lamp,
            Self::Crawler,
            Self::Wisp,
            Self::Flare,
        ]
        .into_iter()
        .find(|&name| name.family() == family)
        .unwrap()
    }
}

const fn cell([x, y]: [u16; 2]) -> Cell {
    Pair { x, y }
}

fn species_row(name: &str, owner_name: &str) -> SpeciesRow {
    SpeciesRow {
        species: species(name),
        owner: owner(owner_name),
    }
}

fn population_entry(name: FamilyName, place: usize) -> PopulationEntry {
    PopulationEntry {
        family: name.family(),
        place: actor_place(place),
    }
}

fn population(names: &[FamilyName]) -> Vec<PopulationEntry> {
    names
        .iter()
        .map(|&name| population_entry(name, 0))
        .collect()
}

fn actor_place(index: usize) -> Pair<types::Px> {
    Pair {
        x: Wrapping(64_u16.strict_add(u16::try_from(index).unwrap())),
        y: Wrapping(64),
    }
}

const fn no_blocks() -> RoomContent {
    RoomContent {
        reactions: BTreeMap::new(),
        doors: DoorExits::empty(),
    }
}

fn calm(cells_name: CellPictures) -> VersionPlan {
    VersionPlan {
        cells: cells(cells_name),
        slopes: PackedSlopes(Vec::new()),
        blocks: no_blocks(),
        screens: ScreensAtStart::Preset(Vec::from([ScreenKind::Open, ScreenKind::Closed])),
        placements: Vec::new(),
        tileset: STEEL,
        patches: Vec::new(),
        owner_sets: owner_sets(),
        species: Vec::from([species_row("Drone", "DroneOwner")]),
        population: population(&[FamilyName::Drone]),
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
            .filter(|&name| name != NONE)
            .map(|name| MusicSet::new(Cow::Owned(name.to_owned()))),
        track: match track {
            NONE => None,
            SILENCE => Some(MusicHeard::Silence),
            "Fight" => Some(MusicHeard::Track(MusicTrackSelection::Place(
                MusicPlace::new(1).expect("first local piece"),
            ))),
            name => Some(MusicHeard::Track(MusicTrackSelection::Shared(
                MusicTrack::new(Cow::Owned(name.to_owned())),
            ))),
        },
    }
}

fn escape_screen(i: usize) -> ScreenKind {
    if i % 3 == 0 {
        ScreenKind::Closed
    } else {
        ScreenKind::Open
    }
}

fn escape_screens() -> [ScreenKind; SCREEN_COUNT] {
    core::array::from_fn(escape_screen)
}

fn escape() -> VersionPlan {
    let population = Vec::from([
        population_entry(FamilyName::Vent, 0),
        population_entry(FamilyName::Vent, 1),
        population_entry(FamilyName::Drone, 0),
        population_entry(FamilyName::Lamp, 0),
    ]);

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
        species: Vec::from([
            species_row("Drone", "DroneOwner"),
            species_row("Vent", "VentOwner"),
            species_row("Lamp", "LampOwner"),
        ]),
        population,
        setup: VersionSetup::Shaft {
            version: ShaftVersion::Escape,
            door_top: cell(DOOR_TOP),
        },
        music: room_music("Lair", "Fight"),
        ..calm(CellPictures::EscapeCells)
    }
}

fn mixed() -> VersionPlan {
    VersionPlan {
        species: Vec::from([
            species_row("Vent", "VentOwner"),
            species_row("Hatch", "HatchOwner"),
            species_row("Drone", "MixedDroneOwner"),
        ]),
        population: population(&[FamilyName::Vent, FamilyName::Hatch, FamilyName::Drone]),
        ..calm(CellPictures::CalmCells)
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
        samus: Pair {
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
                    ..calm(CellPictures::BackCells)
                },
            },
            ConditionalVersion {
                condition: Condition::Has(Item::MorphBall),
                plan: mixed(),
            },
        ]),
        usual: calm(CellPictures::CalmCells),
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

struct MarkedDoor {
    at: Cell,
    mark: Mark,
}

fn marked_door(at: [u16; 2], mark: Mark) -> MarkedDoor {
    MarkedDoor { at: cell(at), mark }
}

fn door_mark(place: u16) -> Mark {
    Mark::Door(DoorMark {
        door: DoorPlace(place),
        flag: RoomMarkFlag::Clear,
    })
}

fn door_cells<const N: usize>(marks: [MarkedDoor; N], exits: Vec<DoorExit>) -> VersionPlan {
    let plan = calm(CellPictures::CalmCells);
    let mut cells = plan.cells;
    for MarkedDoor { at, mark } in marks {
        let placed = cells.get_mut(at).unwrap();
        let door = RoomCell {
            kind: CellKind::Door,
            mark,
            look: placed.look,
        };
        placed.clone_from(&door);
    }
    VersionPlan {
        blocks: RoomContent {
            reactions: BTreeMap::new(),
            doors: DoorExits::new(exits).unwrap(),
        },
        cells,
        ..plan
    }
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
        flag: RoomMarkFlag::Clear,
    }]))
}

fn stand_in(at: [u16; 2]) -> Vec<Placement> {
    Vec::from([Placement::StandIn {
        cell: cell(at),
        way: StandInWay::Across,
        reach: -1,
    }])
}

struct NamedRoomPlan {
    name: String,
    plan: RoomPlan,
}

fn named_room(name: &str, plan: RoomPlan) -> NamedRoomPlan {
    NamedRoomPlan {
        name: name.to_owned(),
        plan,
    }
}

fn door_faults() -> Vec<NamedRoomPlan> {
    Vec::from([
        named_room(
            "MarklessDoor",
            faulty(door_cells(
                [marked_door(DOOR_CELL, Mark::Number(0))],
                Vec::new(),
            )),
        ),
        named_room(
            "UnlistedDoor",
            faulty(door_cells(
                [marked_door(DOOR_CELL, door_mark(2))],
                Vec::new(),
            )),
        ),
        named_room(
            "ExitNowhere",
            faulty(door_cells(
                [marked_door(DOOR_CELL, door_mark(0))],
                exit_nowhere(),
            )),
        ),
        named_room(
            "MixedDoors",
            faulty(door_cells(
                [
                    marked_door(DOOR_CELL, door_mark(0)),
                    marked_door(LATER_DOOR_CELL, Mark::Number(0)),
                ],
                exit_nowhere(),
            )),
        ),
    ])
}

fn slope_faults() -> Vec<NamedRoomPlan> {
    Vec::from([
        named_room(
            "BadSlope",
            faulty(VersionPlan {
                slopes: slope(SLOPE_CELL, UNKNOWN_SHAPE),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "FarSlope",
            faulty(VersionPlan {
                slopes: slope(OUTSIDE, KNOWN_SHAPE),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "FarBoth",
            faulty(VersionPlan {
                placements: stand_in(OUTSIDE),
                slopes: slope(SLOPE_CELL, UNKNOWN_SHAPE),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "Flat",
            RoomPlan {
                size: Pair { x: 0, y: 1 },
                ..faulty(VersionPlan {
                    screens: ScreensAtStart::Preset(Vec::new()),
                    ..calm(CellPictures::CalmCells)
                })
            },
        ),
    ])
}

fn species_faults() -> Vec<NamedRoomPlan> {
    Vec::from([
        named_room(
            "BadAnswer",
            faulty(VersionPlan {
                species: Vec::from([species_row("Wisp", "WispOwner")]),
                population: population(&[FamilyName::Wisp]),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadOwner",
            faulty(VersionPlan {
                species: Vec::from([species_row("Drone", STRAY_OWNER)]),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadGlow",
            faulty(VersionPlan {
                species: Vec::from([species_row("Flare", "FlareOwner")]),
                population: population(&[FamilyName::Flare]),
                ..calm(CellPictures::CalmCells)
            }),
        ),
    ])
}

fn bad_rooms() -> Vec<NamedRoomPlan> {
    Vec::from([
        named_room(
            "BadTiles",
            faulty(VersionPlan {
                tileset: GLASS,
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadSpecies",
            faulty(VersionPlan {
                species: Vec::from([species_row("Ghost", "GhostOwner")]),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadScreens",
            faulty(VersionPlan {
                screens: ScreensAtStart::Preset(Vec::from([ScreenKind::Open])),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadPlace",
            faulty(VersionPlan {
                placements: stand_in(OUTSIDE),
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "BadPart",
            faulty(VersionPlan {
                placements: Vec::from([Placement::OtherPart]),
                ..calm(CellPictures::CalmCells)
            }),
        ),
    ])
}

fn bad_layouts() -> Vec<NamedRoomPlan> {
    let vast_screens = Vec::from_iter(std::iter::repeat_n(ScreenKind::Open, 56));
    Vec::from([
        named_room(
            "BadExit",
            faulty(VersionPlan {
                blocks: RoomContent {
                    reactions: BTreeMap::new(),
                    doors: DoorExits::new(Vec::from([DoorExit {
                        key: DoorPlace(1),
                        exit: DoorLeads::ToAnotherRoom(doorway("FromVault")),
                    }]))
                    .unwrap(),
                },
                ..calm(CellPictures::CalmCells)
            }),
        ),
        named_room(
            "Vast",
            RoomPlan {
                size: Pair { x: 8, y: 7 },
                ..faulty(VersionPlan {
                    screens: ScreensAtStart::Preset(vast_screens),
                    ..calm(CellPictures::CalmCells)
                })
            },
        ),
        named_room(
            "BadFamily",
            faulty(VersionPlan {
                species: Vec::from([species_row("Crawler", "CrawlerOwner")]),
                population: population(&[FamilyName::Crawler]),
                ..calm(CellPictures::CalmCells)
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

fn doorway_plan(room: RoomId, rule: DoorRule) -> DoorwayPlan {
    DoorwayPlan {
        room,
        rule,
        items_dark: rooms::doors::ItemVisibility::Visible,
    }
}

fn content() -> LoaderContent {
    plans().prepare()
}

struct DoorwayFixture {
    id: DoorwayId,
    room: RoomId,
    rule: DoorRule,
}

fn doorways() -> BTreeMap<DoorwayId, DoorwayPlan> {
    [
        DoorwayFixture {
            id: doorway("IntoShaft"),
            room: room_id("Hall"),
            rule: DoorRule::ToCeresShaft,
        },
        DoorwayFixture {
            id: doorway("FromVault"),
            room: room_id("Hall"),
            rule: DoorRule::Nothing,
        },
        DoorwayFixture {
            id: doorway("IntoVast"),
            room: room_id("Vast"),
            rule: DoorRule::Nothing,
        },
        DoorwayFixture {
            id: doorway("IntoAttic"),
            room: room_id("Attic"),
            rule: DoorRule::Nothing,
        },
    ]
    .into_iter()
    .map(|row| (row.id, doorway_plan(row.room, row.rule)))
    .collect()
}

fn samus_colours() -> SamusColours {
    SamusColours {
        beams: BeamPalettes::new(&[BeamColours {
            switched_on: set_of([Beam::Wave]),
            colours: colours("WaveBeam"),
        }])
        .unwrap(),
        suits: enum_map::EnumMap::from_fn(suit_colours),
        flashing: colours("Flash"),
        common: colours("Common"),
    }
}

fn suit_colours(suit: types::suit::Suit) -> SeenColours {
    match suit {
        types::suit::Suit::Power => colours("PowerSuit"),
        types::suit::Suit::Varia => colours("VariaSuit"),
        types::suit::Suit::Gravity => colours("GravitySuit"),
    }
}

fn named_starts() -> enum_map::EnumMap<NamedStart, Option<NamedPlace>> {
    enum_map::EnumMap::from_fn(named_start)
}

fn named_start(start: NamedStart) -> Option<NamedPlace> {
    match start {
        NamedStart::LandingSite => Some(NamedPlace {
            room: room_id("Hall"),
            place: StartPlace(1),
        }),
        NamedStart::StationStart => Some(NamedPlace {
            room: room_id("Hall"),
            place: StartPlace(2),
        }),
        NamedStart::Elsewhere => None,
    }
}

fn species_colours(row: &NamedNumber) -> SeenColours {
    colours(&format!("{}Colours", row.name))
}

struct TilesetRow {
    id: TilesetId,
    name: &'static str,
}

const TILESETS: &[TilesetRow] = &[
    TilesetRow {
        id: STEEL,
        name: "Steel",
    },
    TilesetRow {
        id: RUST,
        name: "Rust",
    },
];

fn tilesets() -> BTreeMap<TilesetId, Tileset> {
    TILESETS.iter().map(|row| (row.id, row.tileset())).collect()
}

impl TilesetRow {
    fn tileset(&self) -> Tileset {
        Tileset {
            colours: tile_colours(self.name),
        }
    }
}

fn plans() -> LoaderPlans {
    let rooms = std::iter::once(named_room("Hall", hall()))
        .chain(bad_rooms())
        .chain(bad_layouts())
        .chain(door_faults())
        .chain(slope_faults())
        .chain(species_faults())
        .map(|row| (room_id(&row.name), row.plan))
        .collect();
    let named_starts = named_starts();
    LoaderPlans {
        rooms,
        doorways: doorways(),
        named_starts,
        tilesets: tilesets(),
        species: SPECIES
            .iter()
            .filter(|row| row.name != "Ghost")
            .map(|row| (Species(row.number), species_colours(row)))
            .collect(),
        samus: samus_colours(),
        slope_shapes: SlopeShapes(
            std::iter::once(ShapeNumber(KNOWN_SHAPE))
                .map(|shape| (shape, solid_square()))
                .collect(),
        ),
        flashbacks: FlashbackRooms {
            fight: intro_grid(FIGHT_PICTURE, 0),
            discovery: intro_grid(DISCOVERY_PICTURE, 0),
        },
    }
}

fn solid_square() -> SlopeShape {
    SlopeShape::Square(std::array::repeat(std::array::repeat(
        types::Quarter::Solid,
    )))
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
    let mut plans = LoaderPlans::clone(content);
    let hazy = faulty(VersionPlan {
        setup: sealed_setup(setup.seal_top),
        haze: setup.places_haze,
        ..calm(CellPictures::CalmCells)
    });
    let _ = plans.rooms.insert(room_id("Hazy"), hazy);
    let _ = plans.doorways.insert(
        doorway("IntoHazy"),
        doorway_plan(room_id("Hazy"), DoorRule::Nothing),
    );
    plans.prepare()
}

const FIRST_RANDOM: u16 = 19;
const BASE_SPLIT: ViewSplit = ViewSplit::HudAbove(ScreenLines(20));

fn old_screens() -> Screens {
    Screens {
        size: ScreensSize::new(1, 1).unwrap(),
        kinds: std::array::repeat(ScreenKind::Short),
    }
}

struct Owners {
    blocks: tilemap::State,
    music: RoomMusic,
    view: RoomView,
    camera: camera::Room,
    map: hud::Room,
    area: Area,
    palettes: Palettes,
    random: RandomSequence,
    intro_grid: CollisionGrid,
    intro_samus: IntroActor,
}

impl Owners {
    fn carry(&self) -> LoadCarry {
        LoadCarry {
            palettes: self.palettes.clone(),
            random: self.random,
        }
    }
}

fn owners() -> Owners {
    owners_with_palettes(held_palettes())
}

const fn held_place(slot: usize) -> Place {
    match slot {
        0 | 1 => Place::OtherPart,
        _ => Place::Free,
    }
}

fn owners_with_palettes(palettes: Palettes) -> Owners {
    let places = Places(core::array::from_fn(held_place));
    Owners {
        blocks: tilemap::State {
            cells: cells(CellPictures::Old),
            places,
            screens: old_screens(),
        },
        music: room_music(OLD, OLD),
        palettes,
        view: RoomView {
            split: BASE_SPLIT,
            ..SHAFT_ENTRY_VIEW
        },
        camera: camera::Room::new(SCREEN_COUNT, Pair { x: 1, y: 1 }, heights([0, 0])).unwrap(),
        map: hud::Room {
            cell: Pair { x: 0, y: 0 },
            blocks: Pair { x: 16, y: 16 },
        },
        area: Area::Crateria,
        random: RandomSequence {
            number: RandomNumber(FIRST_RANDOM),
        },
        intro_grid: intro_grid(INTRO_OLD_PICTURE, 1),
        intro_samus: IntroActor {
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

fn beams_of(before: &Before) -> Set<Beam> {
    let Some(equipped) = &before.beams else {
        return set_of([Beam::Wave]);
    };
    equipped.iter().copied().collect()
}

fn run_of(before: &Before) -> Progress {
    let inventory = Inventory {
        beams_switched_on: beams_of(before),
        items_switched_on: before.suit.iter().flatten().copied().collect(),
        items: before.items.iter().flatten().copied().collect(),
        ..Inventory::default()
    };
    let defeated = enum_map::EnumMap::from_fn(|area| match area {
        Area::Ceres => before
            .defeated
            .iter()
            .flatten()
            .map(|boss| match boss {
                DefeatedBoss::CeresRidley => BossKind::MainBoss,
            })
            .collect(),
        Area::Brinstar
        | Area::Crateria
        | Area::Maridia
        | Area::Norfair
        | Area::Tourian
        | Area::WreckedShip => Set::default(),
    });
    Progress {
        inventory,
        defeated,
        ..Progress::default()
    }
}

#[derive(Default)]
struct Seen {
    refused: Option<RoomLoadRefusal>,
    destination: Option<RoomVersion>,
    let_go: Set<Belonging>,
    setup: Option<RoomSetup>,
    cap_behind_samus: Option<DoorwayId>,
    haze: Option<HazeColour>,
    population: Option<Population>,
    completion: Option<RoomLoadCompletion>,
}

struct Outcome {
    owners: Owners,
    seen: Seen,
}

fn work_starts(starts: Option<u16>) -> PopulationWorkStarts {
    match starts {
        Some(positions) => PopulationWorkStarts::new(positions).expect("1 to 65,535 work starts"),
        None => Phase::POPULATION_WORK_STARTS,
    }
}

fn start_request(before: &Before) -> RoomLoadRequest {
    match before.start {
        Some(start) => RoomLoadRequest::Named(start),
        None => RoomLoadRequest::Into {
            room: room_id(before.room.as_deref().unwrap()),
            entrance: match before.entrance.clone().unwrap() {
                EntranceRecord::Doorway(name) => Entrance::Doorway(doorway(&name)),
                EntranceRecord::Place { place } => Entrance::Place(StartPlace(place)),
            },
        },
    }
}

fn load_of(before: &Before) -> Option<RoomLoad> {
    match before.kind {
        KindName::Passage => Some(RoomLoad::Passage {
            doorway: doorway(before.doorway.as_deref().unwrap()),
            work_starts: work_starts(before.population_work_starts),
        }),
        KindName::Start => Some(RoomLoad::Start {
            request: start_request(before),
            preface: before.preface.unwrap().phase(),
        }),
        KindName::Flashback => None,
    }
}

fn destination(outcome: &Outcome) -> Option<RoomVersion> {
    outcome.seen.destination
}

fn plan_of(content: &LoaderContent, destination: RoomVersion) -> &VersionPlan {
    content.version_plan(destination).unwrap()
}

fn family_run(family: FamilyName) -> Option<ColourRun<ColourOwner>> {
    match family {
        FamilyName::Vent => Some(ColourRun {
            over: owner("VentOwner"),
            colours: glow("VentGlow"),
        }),
        FamilyName::Lamp => Some(ColourRun {
            over: owner("LampOwner"),
            colours: glow("LampGlow"),
        }),
        FamilyName::Flare => Some(ColourRun {
            over: owner(STRAY_OWNER),
            colours: glow("FlareGlow"),
        }),
        FamilyName::Wisp | FamilyName::Drone | FamilyName::Hatch | FamilyName::Crawler => None,
    }
}

fn families_answer(population: &Population, music: Vec<MusicRequest>) -> Option<PopulationReply> {
    let families = population
        .entries
        .iter()
        .map(|entry| FamilyName::of(entry.family));
    let colours = families.clone().filter_map(family_run).collect();
    let draws = families
        .clone()
        .filter(|family| matches!(family, FamilyName::Vent))
        .fold(0_u16, |draws, _| draws.saturating_add(1));
    if families
        .clone()
        .any(|family| matches!(family, FamilyName::Wisp))
    {
        None
    } else {
        Some(PopulationReply {
            colours,
            draws,
            music,
        })
    }
}

fn run_flashback(before: &Before, content: &LoaderContent) -> Outcome {
    let mut owners = owners();
    let mut load = FlashbackLoad::new(before.flashback.unwrap());
    let intro_grid = load
        .turn(&content.flashbacks, &mut owners.intro_samus)
        .expect("a flashback opens its grid");
    assert_eq!(load.done, FlashbackLoadProgress::Placed);
    Outcome {
        owners: Owners {
            intro_grid,
            ..owners
        },
        seen: Seen::default(),
    }
}

fn run(vector: &Vector, content: &LoaderContent) -> Outcome {
    let before = &vector.before;
    if before.kind == KindName::Flashback {
        run_flashback(before, content)
    } else {
        run_load(vector, content)
    }
}

const fn unplaced(reply: PopulationReply) -> PopulationAnswer<()> {
    PopulationAnswer {
        placement: (),
        reply,
    }
}

fn reply_to(
    population: &Population,
    family_reply: Option<ColourRun<ColourOwner>>,
    music: Vec<MusicRequest>,
    id: &str,
) -> Option<PopulationReply> {
    match family_reply {
        Some(reply) => {
            assert_eq!(
                Vec::from_iter(population.entries.iter().map(|entry| entry.family)),
                [FamilyName::Drone.family()],
                "{id}: expected one Drone in the family request"
            );
            Some(PopulationReply {
                colours: Vec::from([reply]),
                draws: 0,
                music,
            })
        }
        None => families_answer(population, music),
    }
}

fn run_load(vector: &Vector, content: &LoaderContent) -> Outcome {
    let before = &vector.before;
    let RoomLoadFixture {
        owners,
        family_reply,
    } = RoomLoadFixture::new(before.family_reply_set);
    let run = run_of(before);
    let turn = LoadTurn {
        load: load_of(before).expect("a flashback is a load of its own"),
        content,
        run: &run,
    };
    let music = before.family_placement_requests.clone().unwrap_or_default();
    let haze_colour = rooms::ceres_setup::haze_colour(CeresDefeat::MainBoss.outcome(&run.defeated));
    let resolved = turn.resolve(&owners.carry(), haze_colour, |population| {
        reply_to(population, family_reply, music, &vector.id).map(unplaced)
    });
    match resolved {
        Ok(None) => Outcome {
            owners,
            seen: Seen::default(),
        },
        Ok(Some(ResolvedRoom { parts, placed: () })) => built_outcome(parts, owners),
        Err(refusal) => Outcome {
            owners,
            seen: Seen {
                refused: Some(refusal),
                ..Seen::default()
            },
        },
    }
}

fn built_outcome(parts: RoomParts, owners: Owners) -> Outcome {
    let built = RoomEntry::build(parts, Some(&owners.blocks.screens), owners.view);
    Outcome {
        owners: Owners {
            blocks: built.blocks,
            music: built.music,
            view: built.view,
            camera: built.camera,
            map: built.map,
            area: built.area,
            palettes: built.arrival.palettes,
            random: built.arrival.random,
            ..owners
        },
        seen: Seen {
            refused: None,
            destination: Some(built.arrival.destination),
            let_go: built.let_go,
            setup: built.setup,
            cap_behind_samus: built.cap_behind_samus,
            haze: built.arrival.haze,
            population: Some(built.arrival.population),
            completion: built.arrival.completion,
        },
    }
}

const ALL_PARTS: [LoadPart; 10] = [
    LoadPart::AsksMusic,
    LoadPart::ChoosesVersion,
    LoadPart::Colours,
    LoadPart::FetchesTiles,
    LoadPart::LaysOutCells,
    LoadPart::LetsGo,
    LoadPart::MapsRoom,
    LoadPart::PlacesActors,
    LoadPart::ResetsView,
    LoadPart::SetsUp,
];

fn done(outcome: &Outcome) -> &[LoadPart] {
    match destination(outcome) {
        Some(_) => &ALL_PARTS,
        None => &[],
    }
}

fn check_cell_pictures(expected: CellPictures, owners: &Owners, found: &mut Found) {
    let intro = owners
        .intro_grid
        .cells
        .first()
        .expect("the intro grid's first cell")
        .look
        .picture;
    let expected_picture = Picture::new(expected.index()).unwrap();
    if matches!(expected, CellPictures::Fight | CellPictures::Discovery)
        || matches!(intro.index(), FIGHT_PICTURE | DISCOVERY_PICTURE)
    {
        found.check("cells", &expected_picture, &intro);
    } else {
        check_block_pictures(expected_picture, owners, found);
    }
}

fn check_block_pictures(expected_picture: Picture, owners: &Owners, found: &mut Found) {
    let pictures = owners
        .blocks
        .cells
        .cells()
        .iter()
        .map(|cell| cell.look.picture);
    if let Some((index, picture)) = pictures
        .enumerate()
        .find(|&(_, picture)| picture != expected_picture)
    {
        found.check(&format!("cells[{index}]"), &expected_picture, &picture);
    }
}

fn hall_screens_size() -> ScreensSize {
    ScreensSize::new(HALL_SIZE.x, HALL_SIZE.y).unwrap()
}

fn screens_expected(record: &ScreensRecord) -> Screens {
    match record {
        ScreensRecord::Named(Prior::Old) => old_screens(),
        ScreensRecord::Table {
            table: ScreenTable::EscapeScreens,
        } => Screens {
            size: hall_screens_size(),
            kinds: escape_screens(),
        },
        ScreensRecord::Own {
            own,
            rest: ScreenRemainder::Kept,
        } => {
            let mut kinds: [ScreenKind; SCREEN_COUNT] = std::array::repeat(ScreenKind::Short);
            kinds
                .get_mut(..own.len())
                .expect("the room's own screens fit")
                .copy_from_slice(own);
            Screens {
                size: hall_screens_size(),
                kinds,
            }
        }
    }
}

fn scroll_placed(place: &Place) -> Option<PlacedAt> {
    match place {
        Place::Scroll(scroll) => Some(PlacedAt::Scroll(scroll.cell)),
        Place::Free | Place::Running(_) | Place::OtherPart | Place::HeldUntilRun => None,
    }
}

fn placements_now(outcome: &Outcome) -> Vec<PlacedAt> {
    let blocks = &outcome.owners.blocks;
    let Places(places) = &blocks.places;
    let scrolls = places.iter().rev().filter_map(scroll_placed);
    let stand_ins = blocks
        .cells
        .iter_cells()
        .filter(|placed| matches!(placed.cell.mark, Mark::Reach(_)))
        .map(|placed| PlacedAt::StandIn(placed.at));
    scrolls.chain(stand_ins).collect()
}

fn sealed_now(outcome: &Outcome) -> Vec<[u16; 2]> {
    let blocks = &outcome.owners.blocks.cells;
    blocks
        .iter_cells()
        .filter(|placed| placed.cell.kind == CellKind::Solid)
        .map(|placed| [placed.at.x, placed.at.y])
        .collect()
}

struct ShownPalette {
    phase: String,
    palette: Palette,
}

fn check_palette(
    shown: &ShownPalette,
    expected: &ColoursRecord,
    plan: Option<&VersionPlan>,
    found: &mut Found,
) {
    match expected {
        ColoursRecord::Listed(owners) => check_owner_rows(shown, owners, plan, found),
        ColoursRecord::Named(Prior::Old) => {
            let Palette(held) = &shown.palette;
            let Palette(old) = old_palette();
            found.check(&format!("{} every set", shown.phase), &old, held);
        }
    }
}

fn check_owner_rows(
    shown: &ShownPalette,
    owners: &BTreeMap<String, RowRecord>,
    plan: Option<&VersionPlan>,
    found: &mut Found,
) {
    let name = &shown.phase;
    let palette = &shown.palette;
    for (key, record) in owners {
        let layers = match record {
            RowRecord::One(layer_name) => core::slice::from_ref(layer_name),
            RowRecord::Layers(layers) => layers.as_slice(),
        };
        let owner = match key.as_str() {
            "tiles" => ColourOwner::Tiles,
            "beam" => ColourOwner::Beam,
            "suit" => ColourOwner::Suit,
            "flashing" => ColourOwner::Flashing,
            "common" => ColourOwner::Common,
            species_name => species_owner(plan, species_name),
        };
        let expected_colours = if owner == ColourOwner::Tiles {
            tiles_expected(layers)
        } else {
            Some(layered(owner, layers))
        };
        match expected_colours {
            Some(wanted) => {
                found.check(&format!("{name} {key}"), &wanted, &shown_by(palette, owner));
            }
            None => found.note(format!("{name} {key}: expected at least one tile layer")),
        }
    }
}

fn tiles_expected(layers: &[String]) -> Option<Vec<Colour>> {
    let _ = layers.first()?;
    let tiles = layers.iter().fold(None, |prior, name| match name.as_str() {
        OLD => prior,
        tileset => Some(tile_colours(tileset)),
    });
    Some(match tiles {
        Some(complete_tiles) => complete_tiles.set_after_set(),
        None => shown_by(&old_palette(), ColourOwner::Tiles),
    })
}

fn species_owner(plan: Option<&VersionPlan>, name: &str) -> ColourOwner {
    let found = plan
        .expect("a chosen version names its species")
        .species
        .iter()
        .find(|listed| listed.species == species(name))
        .map(|listed| listed.owner);
    assert_ne!(found, None, "{name} is not in the version's species list");
    found.expect("the species is listed")
}

struct Found(Vec<String>);

impl Found {
    fn note(&mut self, message: String) {
        self.0.push(message);
    }

    fn messages(self) -> Vec<String> {
        self.0
    }

    fn check<T: Debug + PartialEq + ?Sized>(&mut self, field: &str, expected: &T, actual: &T) {
        if expected != actual {
            self.0
                .push(format!("{field}: expected {expected:?}, got {actual:?}"));
        }
    }

    fn check_palette_row(
        &mut self,
        field: &str,
        expected: &[u16; ROW_COLOURS],
        actual: &[Colour; ROW_COLOURS],
    ) {
        let pairs = expected.iter().copied().zip(actual.iter().copied());
        for (index, (wanted, observed)) in pairs.enumerate() {
            self.check(&format!("{field}[{index}]"), &wanted, &observed.bits());
        }
    }
}

fn differences(vector: &Vector, outcome: &Outcome, content: &LoaderContent) -> Vec<String> {
    let mut found = Found(Vec::new());
    check_progress(&vector.after, outcome, &mut found);
    check_layout(&vector.after, outcome, &mut found);
    check_setup(&vector.after, outcome, &mut found);
    check_actors(&vector.after, outcome, &mut found);
    check_music(vector, outcome, &mut found);
    check_colours(&vector.after, outcome, content, &mut found);
    check_haze(&vector.after, outcome, &mut found);
    found.messages()
}

fn check_progress(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    found.check(
        "refused",
        &after.refused.unwrap_or(RefusalKind::None),
        &outcome
            .seen
            .refused
            .map(RefusalKind::of)
            .unwrap_or(RefusalKind::None),
    );
    if let Some(version) = after.version {
        found.check(
            "version",
            &version.version(),
            &destination(outcome).map(|chosen| chosen.version),
        );
    }
    if let Some(expected) = &after.done {
        found.check("done", expected.as_slice(), done(outcome));
    }
    if let Some(expected) = &after.let_go {
        found.check(
            "let_go",
            &expected.iter().copied().collect(),
            &outcome.seen.let_go,
        );
    }
    check_view(after, play, found);
}

fn check_view(after: &After, play: &Owners, found: &mut Found) {
    if let Some(view) = &after.view {
        found.check(
            "view",
            view,
            &ViewRecord {
                affine: play.view.affine,
                split: SplitKind::of(play.view.split),
            },
        );
    }
    if let Some(expected) = after.cells {
        check_cell_pictures(expected, play, found);
    }
}

fn check_layout(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    if let Some(record) = &after.screens {
        found.check("screens", &screens_expected(record), &play.blocks.screens);
    }
    if let Some(kind) = after.screens_after_own {
        let own = usize::from(HALL_SIZE.x).strict_mul(usize::from(HALL_SIZE.y));
        let mut rest = play.blocks.screens.kinds.iter().copied().skip(own);
        if let Some(held) = rest.find(|&held| held != kind) {
            found.check("screens_after_own", &kind, &held);
        }
    }
    if let Some(camera) = &after.camera {
        let [across, down] = camera.size;
        let expected = camera::Room::new(
            SCREEN_COUNT,
            Pair { x: across, y: down },
            heights(camera.heights),
        )
        .unwrap();
        found.check("camera", &expected, &play.camera);
        let built = match destination(outcome) {
            Some(_) => ExpectedCameraBuild::Built,
            None => ExpectedCameraBuild::Prior,
        };
        found.check("camera built", &camera.built, &built);
    }
}

fn door_placement(outcome: &Outcome) -> DoorPlacementKind {
    match outcome.seen.setup {
        Some(RoomSetup::Sealed(DoorPlacement::Pending(_))) => DoorPlacementKind::Pending,
        Some(RoomSetup::Sealed(DoorPlacement::Absent)) => DoorPlacementKind::Absent,
        Some(RoomSetup::Unchanged) | None => DoorPlacementKind::None,
    }
}

fn check_setup(after: &After, outcome: &Outcome, found: &mut Found) {
    let play = &outcome.owners;
    if let Some(expected) = &after.placements {
        found.check("placements", expected.as_slice(), &placements_now(outcome));
    }
    if let Some(sealed) = &after.sealed {
        found.check("sealed", sealed.as_slice(), &sealed_now(outcome));
    }
    if let Some(kind_at) = &after.kind_at {
        found.check(
            "kind_at",
            &Some(kind_at.kind),
            &play.blocks.cells.get(cell(kind_at.cell)).map(|c| c.kind),
        );
    }
    if let Some(expected) = after.door_placement {
        found.check("door_placement", &expected, &door_placement(outcome));
    }
    if let Some(cap) = after.cap {
        let placed = match outcome.seen.cap_behind_samus {
            Some(_) => CapPlacement::Placed,
            None => CapPlacement::Absent,
        };
        found.check("cap", &cap, &placed);
    }
    if let Some(map) = &after.map {
        let [x, y] = map.cell;
        let [across, down] = map.blocks;
        let expected = hud::Room {
            cell: Pair { x, y },
            blocks: Pair { x: across, y: down },
        };
        found.check("map", &expected, &play.map);
        found.check("map area", &map.area, &play.area);
    }
}

fn check_given_actors(actors: &ActorsRecord, population: Option<&Population>, found: &mut Found) {
    if let Some(old) = actors.old {
        let actual = match population {
            Some(_) => OldActors::Gone,
            None => OldActors::Kept,
        };
        found.check("actors old", &old, &actual);
    }
    if let Some(placed) = &actors.placed {
        let expected: Vec<ActorFamily> = placed.iter().copied().map(FamilyName::family).collect();
        let actual: Vec<ActorFamily> = population
            .into_iter()
            .flat_map(|group| &group.entries)
            .map(|entry| entry.family)
            .collect();
        found.check("actors placed", &expected, &actual);
    }
    if let Some(given) = actors.given {
        let actual = match population {
            Some(_) => PopulationDelivery::Given,
            None => PopulationDelivery::Pending,
        };
        found.check("actors given", &given, &actual);
    }
}

fn check_actors(after: &After, outcome: &Outcome, found: &mut Found) {
    let population = outcome.seen.population.as_ref();
    if let Some(actors) = &after.actors {
        check_given_actors(actors, population, found);
    }
    if let Some(drawn_from) = after.drawn_from {
        found.check(
            "drawn_from",
            &Some(drawn_from),
            &population.map(|group| group.random),
        );
    }
    if let Some(pending_draws) = after.pending_draws {
        let given = outcome
            .seen
            .completion
            .as_ref()
            .map(|reply| reply.pending_draws);
        found.check("pending_draws", &Some(pending_draws), &given);
    }
    if let Some(random) = after.random {
        found.check("random", &random, &outcome.owners.random.number);
    }
}

fn check_music(vector: &Vector, outcome: &Outcome, found: &mut Found) {
    let after = &vector.after;
    if let Some(music) = &after.music {
        found.check(
            "music",
            &room_music(&music.set, &music.track),
            &outcome.owners.music,
        );
    }
    if let Some(requests) = &after.placement_requests {
        let doorway = doorway(
            vector
                .before
                .doorway
                .as_deref()
                .expect("a passage's doorway"),
        );
        let placement = outcome
            .seen
            .completion
            .as_ref()
            .map(|completion| PlacementMusic {
                doorway: completion.doorway,
                requests: completion.placement_music.clone(),
            });
        let expected = PlacementMusic {
            doorway,
            requests: requests.clone(),
        };
        found.check("placement_requests", &Some(expected), &placement);
    }
    let completes = vector.before.kind == KindName::Passage
        && after.refused.unwrap_or(RefusalKind::None) == RefusalKind::None;
    found.check("completion", &completes, &outcome.seen.completion.is_some());
}

#[derive(Debug, PartialEq)]
struct PlacementMusic {
    doorway: DoorwayId,
    requests: Vec<MusicRequest>,
}

fn check_colours(after: &After, outcome: &Outcome, content: &LoaderContent, found: &mut Found) {
    let chosen = destination(outcome).map(|built| plan_of(content, built));
    let palettes = &outcome.owners.palettes;
    if let Some(heading) = &after.heading {
        let shown = ShownPalette {
            phase: "heading".to_owned(),
            palette: palettes.target.clone(),
        };
        check_palette(&shown, heading, chosen, found);
    }
    if let Some(showing) = &after.showing {
        let shown = ShownPalette {
            phase: "showing".to_owned(),
            palette: palettes.current.clone(),
        };
        check_palette(&shown, showing, chosen, found);
    }
    if let Some(rows) = &after.palette_rows {
        check_palette_rows(rows, palettes, found);
    }
}

fn check_palette_rows(rows: &PaletteRows, palettes: &Palettes, found: &mut Found) {
    found.check_palette_row(
        "target_tile",
        &rows.target_tile,
        palette_row(&palettes.target, FAMILY_TILE_ROW),
    );
    found.check_palette_row(
        "target_sprite",
        &rows.target_sprite,
        palette_row(&palettes.target, FAMILY_SPRITE_ROW),
    );
    found.check_palette_row(
        "current_tile",
        &rows.current_tile,
        palette_row(&palettes.current, FAMILY_TILE_ROW),
    );
    found.check_palette_row(
        "current_sprite",
        &rows.current_sprite,
        palette_row(&palettes.current, FAMILY_SPRITE_ROW),
    );
}

fn palette_row(palette: &Palette, row: usize) -> &[Colour; ROW_COLOURS] {
    let Palette(colours) = palette;
    let (rows, _) = colours.as_chunks::<ROW_COLOURS>();
    rows.get(row).expect("a family palette row")
}

fn check_haze(after: &After, outcome: &Outcome, found: &mut Found) {
    if let Some(record) = &after.haze {
        found.check("haze", &record.expected(), &outcome.seen.haze);
    }
}

fn changed_content(vector: &Vector, content: &LoaderContent) -> Option<LoaderContent> {
    match (vector.before.family_reply_set, &vector.before.haze_setup) {
        (Some(reply), _) => Some(with_family_reply(content, reply)),
        (None, Some(setup)) => Some(with_hazy(content, setup)),
        (None, None) => None,
    }
}

fn with_family_reply(content: &LoaderContent, reply: FamilyReplySet) -> LoaderContent {
    let mut plans = LoaderPlans::clone(content);
    let hall = plans.rooms.get_mut(&room_id("Hall")).unwrap();
    hall.clone_from(&RoomPlan {
        usual: VersionPlan {
            owner_sets: fixture_owner_sets(Some(reply)),
            ..hall.usual.clone()
        },
        ..hall.clone()
    });
    let Tileset {
        colours: TileColours(authored),
    } = plans.tilesets.get(&STEEL).copied().unwrap();
    let mut rows = authored;
    let tile_row = rows.get_mut(FAMILY_TILE_ROW).unwrap();
    *tile_row = RowColours(fixture_colours(14_000));
    let _ = plans.tilesets.insert(
        STEEL,
        Tileset {
            colours: TileColours(rows),
        },
    );
    let _ = plans
        .species
        .insert(species("Drone"), SeenColours(fixture_colours(15_000)));
    plans.prepare()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VectorFile {
    vector: Vec<Vector>,
    history: Vec<screen_history::HistoryCase>,
    population_cuts: Vec<population_cuts::PopulationCuts>,
}

fn load_cases() -> VectorFile {
    let file: VectorFile = vector_file::load("world-room-loader").expect("the vector file reads");
    assert_ne!(file.vector.len(), 0, "the file holds no ordinary cases");
    assert_ne!(file.history.len(), 0, "the file holds no history cases");
    file
}

fn vectors() -> Vec<Vector> {
    load_cases().vector
}

#[test]
fn every_vector_passes() {
    let content = content();
    let _ = vector_file::check_cases(
        vectors()
            .iter()
            .map(|vector| vector_result(vector, &content)),
    )
    .expect("every vector case passes");
}

fn vector_result(vector: &Vector, content: &LoaderContent) -> Result<(), String> {
    vector_file::check_source(&vector.id, &vector.source).expect("the case source is recognized");
    assert_ne!(vector.entries.len(), 0, "{}", vector.id);
    let changed = changed_content(vector, content);
    let case_content = changed.as_ref().unwrap_or(content);
    let outcome = run(vector, case_content);
    vector_file::case_result(&vector.id, &differences(vector, &outcome, case_content))
}

const MOVED_DRONE_SET: u8 = 7;
const MOVED_SUIT_SET: u8 = 2;

#[test]
fn a_passage_lays_both_phases_with_the_destination_version_owner_sets() {
    let drone = owner("DroneOwner");
    let content = with_reassigned_drone(drone);
    let loaded = load_with_reply(
        &content,
        RoomLoad::Start {
            request: RoomLoadRequest::Into {
                room: room_id("Hall"),
                entrance: Entrance::Place(StartPlace(1)),
            },
            preface: LoadPhase::Ready,
        },
        &owners().carry(),
        Vec::new(),
    );
    assert_eq!(loaded.destination.version, Version::Default);
    let prior = LoadCarry {
        palettes: loaded.palettes,
        random: loaded.random,
    };
    let reply_colour = Colour::new(16_001).unwrap();
    let arrived = load_with_reply(
        &content,
        RoomLoad::Passage {
            doorway: doorway("FromVault"),
            work_starts: work_starts(None),
        },
        &prior,
        Vec::from([ColourRun {
            over: drone,
            colours: Vec::from([reply_colour]),
        }]),
    );
    assert_eq!(arrived.destination.version, Version::Conditional(1));
    assert_passage_colours(&prior.palettes, &arrived.palettes, reply_colour);
}

fn with_reassigned_drone(drone: ColourOwner) -> LoaderContent {
    let mut plans = plans();
    let hall = plans.rooms.get_mut(&room_id("Hall")).unwrap();
    let usual_species = &hall.usual.species;
    let arrived_by = hall.versions.get_mut(1).unwrap();
    assert_eq!(usual_species, &arrived_by.plan.species);
    assert_eq!(usual_species.first().unwrap().owner, drone);
    let mut sets = OwnerSets {
        suit: sprite_set(MOVED_SUIT_SET),
        ..arrived_by.plan.owner_sets.clone()
    };
    let number = match drone {
        ColourOwner::Actor(ActorOwner(number)) => Some(number),
        ColourOwner::Tiles
        | ColourOwner::Beam
        | ColourOwner::Suit
        | ColourOwner::Flashing
        | ColourOwner::Common => None,
    };
    let slot = sets
        .actors_by_number
        .get_mut(usize::from(number.unwrap()))
        .unwrap();
    *slot = Some(ActorSet::Sprite(sprite_set(MOVED_DRONE_SET)));
    arrived_by.clone_from(&ConditionalVersion {
        plan: VersionPlan {
            owner_sets: sets,
            ..arrived_by.plan.clone()
        },
        ..arrived_by.clone()
    });
    plans.prepare()
}

fn load_with_reply(
    content: &LoaderContent,
    load: RoomLoad,
    carry: &LoadCarry,
    colours: Vec<ColourRun<ColourOwner>>,
) -> rooms::loader::RoomArrival {
    let run = Progress {
        inventory: Inventory {
            beams_switched_on: set_of([Beam::Wave]),
            ..Inventory::default()
        },
        ..Progress::default()
    };
    let turn = LoadTurn {
        load,
        content,
        run: &run,
    };
    let haze_colour = rooms::ceres_setup::haze_colour(CeresDefeat::MainBoss.outcome(&run.defeated));
    turn.resolve(carry, haze_colour, |_| {
        Some(unplaced(PopulationReply {
            colours,
            draws: 0,
            music: Vec::new(),
        }))
    })
    .unwrap()
    .unwrap()
    .parts
    .arrival
}

fn assert_passage_colours(prior: &Palettes, actual: &Palettes, reply_colour: Colour) {
    let old_drone_row = palette_row(&prior.target, 8 + usize::from(D_SET));
    let drone_colours = named_colours::<SEEN_COLOURS>("DroneColours");
    assert_eq!(old_drone_row.get(1..).unwrap(), drone_colours);

    let moved_row = 8 + usize::from(MOVED_DRONE_SET);
    let prior_row = palette_row(&prior.target, moved_row);
    let drone_row = palette_row(&actual.target, moved_row);
    assert_eq!(drone_row.first(), prior_row.first());
    assert_eq!(drone_row.get(1), Some(&reply_colour));
    assert_eq!(drone_row.get(2..), drone_colours.get(1..));
    let suit_row = palette_row(&actual.target, 8 + usize::from(MOVED_SUIT_SET));
    assert_eq!(
        suit_row.get(1..).unwrap(),
        named_colours::<SEEN_COLOURS>("PowerSuit")
    );
    assert_eq!(actual.current, prior.current);
    assert_eq!(
        palette_row(&actual.target, 8 + usize::from(D_SET)),
        old_drone_row
    );
}

#[test]
fn prepared_geometry_refuses_only_the_selected_version_in_load_order() {
    let vector = vectors()
        .into_iter()
        .find(|vector| vector.id == "RL-passage-whole")
        .unwrap();
    let prepared = with_preset_screens(content());
    assert_eq!(run(&vector, &prepared).seen.refused, None);

    let updated = with_hall_crawlers(prepared);
    assert_eq!(
        run(&vector, &updated).seen.refused,
        Some(RoomLoadRefusal::FamilyNotTaken)
    );

    let after_ridley = icy_after_ridley(vector, &updated);
    assert_eq!(
        run(&after_ridley, &with_glass_hall(updated)).seen.refused,
        Some(RoomLoadRefusal::UnknownTileset)
    );
}

fn icy_after_ridley(vector: Vector, updated: &LoaderContent) -> Vector {
    let whole = vector.before;
    let icy = Vector {
        before: Before {
            beams: Some(Vec::from([Beam::Ice])),
            ..whole
        },
        ..vector
    };
    assert_eq!(
        run(&icy, updated).seen.refused,
        Some(RoomLoadRefusal::NoBeamColours)
    );
    let icy_before = icy.before;
    let after_ridley = Vector {
        before: Before {
            defeated: Some(Vec::from([DefeatedBoss::CeresRidley])),
            ..icy_before
        },
        ..icy
    };
    assert_eq!(
        run(&after_ridley, updated).seen.refused,
        Some(RoomLoadRefusal::ScreenCountMismatch)
    );
    after_ridley
}

fn with_preset_screens(content: LoaderContent) -> LoaderContent {
    with_hall_version(content, |plan| VersionPlan {
        screens: ScreensAtStart::Preset(Vec::new()),
        ..plan
    })
}

fn with_hall_version(
    content: LoaderContent,
    edit: impl FnOnce(VersionPlan) -> VersionPlan,
) -> LoaderContent {
    let mut plans = content.into_plans();
    let hall = plans.rooms.remove(&room_id("Hall")).unwrap();
    let mut versions = hall.versions;
    let first = versions.remove(0);
    versions.insert(
        0,
        ConditionalVersion {
            plan: edit(first.plan),
            ..first
        },
    );
    let _ = plans
        .rooms
        .insert(room_id("Hall"), RoomPlan { versions, ..hall });
    plans.prepare()
}

fn with_hall_crawlers(content: LoaderContent) -> LoaderContent {
    let mut plans = content.into_plans();
    let hall = plans.rooms.get_mut(&room_id("Hall")).unwrap();
    hall.usual
        .population
        .extend(population(&[FamilyName::Crawler]));
    plans.prepare()
}

fn with_glass_hall(content: LoaderContent) -> LoaderContent {
    with_hall_version(content, |plan| VersionPlan {
        tileset: GLASS,
        ..plan
    })
}

#[test]
fn a_start_waits_for_its_preface_before_checking_its_request() {
    let content = content();
    let found = vectors()
        .into_iter()
        .find(|vector| vector.id == "RL-start-waits")
        .unwrap();
    let found_before = found.before;
    let elsewhere = Vector {
        before: Before {
            start: Some(NamedStart::Elsewhere),
            ..found_before
        },
        ..found
    };
    check_waiting(&run(&elsewhere, &content));

    let waiting_before = elsewhere.before;
    let ready = Vector {
        before: Before {
            preface: Some(Preface::Ready),
            ..waiting_before
        },
        ..elsewhere
    };
    assert_eq!(
        run(&ready, &content).seen.refused,
        Some(RoomLoadRefusal::UnsupportedStart)
    );
}

fn check_waiting(waiting: &Outcome) {
    assert_eq!(waiting.seen.refused, None);
    assert_eq!(
        waiting.seen.destination, None,
        "waiting.seen.destination must be None"
    );
    assert_eq!(
        waiting.seen.population, None,
        "waiting.seen.population must be None"
    );
    assert_eq!(waiting.seen.let_go, Set::default());
    assert_eq!(
        waiting.seen.completion, None,
        "waiting.seen.completion must be None"
    );
}

#[test]
fn owners_sharing_a_set_show_the_colours_laid_last() {
    let sets = owner_sets();
    let mut palette = old_palette();
    let vent = owner("VentOwner");
    let hatch = owner("HatchOwner");
    palette
        .lay(&sets, vent, &named_colours::<SEEN_COLOURS>("VentColours"))
        .unwrap();
    palette
        .lay(&sets, hatch, &named_colours::<SEEN_COLOURS>("HatchColours"))
        .unwrap();
    assert_eq!(
        shown_by(&palette, vent),
        named_colours::<SEEN_COLOURS>("HatchColours")
    );
    assert_eq!(
        shown_by(&palette, hatch),
        named_colours::<SEEN_COLOURS>("HatchColours")
    );
}

#[test]
fn a_lay_over_an_owner_with_no_set_lays_nothing() {
    let mut palette = old_palette();
    let stray = owner(STRAY_OWNER);
    assert_eq!(
        palette.lay(&owner_sets(), stray, &glow("FlareGlow")).ok(),
        None
    );
    assert_eq!(palette, old_palette());
}
