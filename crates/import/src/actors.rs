use data::assets::actors::SpriteSet;
mod door;
pub(crate) use door::LEFT_CLOSED_FIGURE;
pub use door::door_program;

use crate::art::Depth;
use crate::enemy::SpeciesKey;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use actors::bosses::ridley::baby::BabyColours;
use data::assets::actors::{
    Actors, BRINSTAR_FACE_BLOCK, BeaconColours, CERES_DOOR, CERES_RIDLEY, CeresRidleyColours,
    DoorEnemyTiles, ELEVATOR, EnemyGraphics, EnemySheets, EnemyTilePatch, EnemyTileSource, GEEGA,
    Getaway, MORPH_BALL_EYE, ROACH, SIDEHOPPER, SUPER_SIDEHOPPER, Species, ZOOMER,
};
use data::assets::art::{Colour, ROW_COLOURS, TileRef};
use data::assets::world::{self, ActorFamily, Pair, PopulationEntry, Side, VentFacing, VentMount};
use data::id::SpeciesId;
use data::spritemap::Spritemap;
use std::collections::btree_map::Entry;
use std::num::Wrapping;

struct SpeciesPlace {
    id: SpeciesId,
    pointer: SpeciesKey,
}

impl SpeciesPlace {
    const fn new(id: SpeciesId, pointer: SpeciesKey) -> Self {
        Self { id, pointer }
    }
}

const PLACES: [SpeciesPlace; 10] = [
    SpeciesPlace::new(MORPH_BALL_EYE, SpeciesKey::MORPH_BALL_EYE),
    SpeciesPlace::new(ELEVATOR, SpeciesKey::ELEVATOR),
    SpeciesPlace::new(BRINSTAR_FACE_BLOCK, SpeciesKey::BRINSTAR_FACE_BLOCK),
    SpeciesPlace::new(SUPER_SIDEHOPPER, SpeciesKey(0xd9bf)),
    SpeciesPlace::new(CERES_DOOR, CERES_DOOR_PLACE),
    SpeciesPlace::new(CERES_RIDLEY, CERES_RIDLEY_PLACE),
    SpeciesPlace::new(SIDEHOPPER, SpeciesKey(0xd93f)),
    SpeciesPlace::new(GEEGA, SpeciesKey(0xf253)),
    SpeciesPlace::new(ZOOMER, SpeciesKey(0xdcff)),
    SpeciesPlace::new(ROACH, SpeciesKey(0xd87f)),
];

pub(crate) fn species_ids() -> impl Iterator<Item = SpeciesId> {
    PLACES.iter().map(|entry| entry.id)
}

const CERES_DOOR_PLACE: SpeciesKey = SpeciesKey(0xe23f);
const CERES_RIDLEY_PLACE: SpeciesKey = SpeciesKey(0xe13f);
const CERES_STEAM_PLACE: SpeciesKey = SpeciesKey(0xe1ff);
const PALETTE_POINTER: usize = 2;
const PALETTE_BANK: usize = 0x0c;
const END_OF_SET: u16 = 0xffff;
const ENTRY_BYTES: usize = 4;
const COMMON: RomAddress = RomAddress::new(0x9a, 0x81a0);
const COMMON_TILES: RomAddress = RomAddress::new(0x9a, 0xea00);
const COMMON_TILE_COUNT: usize = 16;
const FIXED_TILE_PLACEMENT: u16 = 0x8000;
const TILE_BYTES: u16 = 32;
const TILE_WORDS: usize = Depth::Four.tile_bytes() / size_of::<u16>();
const FLASH: RomAddress = RomAddress::new(0x9a, 0xfc00);
const BEACON: RomAddress = RomAddress::new(0xa6, 0xf871);
const RIDLEY_ROOM: RomAddress = RomAddress::new(0xa6, 0xe16f);
pub(crate) fn baby_sets() -> enum_map::EnumMap<BabyColours, RomAddress> {
    enum_map::EnumMap::from_fn(baby_set)
}

const fn baby_set(colours: BabyColours) -> RomAddress {
    match colours {
        BabyColours::Rest => RomAddress::new(0xa6, 0xe1f1),
        BabyColours::Glow1 => RomAddress::new(0xa6, 0xe20f),
        BabyColours::Glow2 => RomAddress::new(0xa6, 0xe22d),
        BabyColours::Glow3 => RomAddress::new(0xa6, 0xe24b),
    }
}

const EYE_STEPS: RomAddress = RomAddress::new(0xa6, 0xe269);
const END_OF_STEPS: u8 = 0xff;
const EYE_SETS: RomAddress = RomAddress::new(0xa6, 0xe2aa);
const BODY_SETS: RomAddress = RomAddress::new(0xa6, 0xe30a);
const GETAWAY_BODY: RomAddress = RomAddress::new(0xa6, 0xa9e3);
const GETAWAY_WALLS: RomAddress = RomAddress::new(0xa6, 0xaa01);
const GETAWAY_LEFT: RomAddress = RomAddress::new(0xa6, 0xaa2f);
const GETAWAY_RIGHT: RomAddress = RomAddress::new(0xa6, 0xaa3f);
const TAIL_WORTH_LOAD: RomAddress = RomAddress::new(0xa6, 0xa216);
const LOAD: u8 = 0xa9;
const TAIL_WORTH_STORE: [u8; 4] = [0x8f, 0x38, 0x78, 0x7e];
const FADE_SETS: usize = 16;
const ROM_HALF: u16 = 0x8000;
const ROW_BYTES: usize = 2 * ROW_COLOURS;

pub(crate) fn drawing_depths(
    rom: Lorom<'_>,
) -> Result<data::assets::actors::DrawingDepths, Refused> {
    let depth = |key| {
        crate::enemy::species(rom, key)?
            .graphics
            .tiles
            .layer
            .try_into()
            .map_err(|_| Refused::new("actor drawing depth", Why::Range))
    };
    Ok(data::assets::actors::DrawingDepths {
        overlay: depth(CERES_DOOR_PLACE)?,
        vent: depth(CERES_STEAM_PLACE)?,
        ridley: depth(CERES_RIDLEY_PLACE)?,
    })
}

fn species_palette(
    rom: Lorom<'_>,
    &SpeciesPlace { id, pointer }: &SpeciesPlace,
) -> Result<Species, Refused> {
    let name = format!("species {} palette", id.0);
    let read = Reader::new(rom, &name);
    let header = pointer.address();
    let [bank, _] = read
        .word(read.advance(header, PALETTE_BANK)?)?
        .to_le_bytes();
    let palette_pointer = read.word(read.advance(header, PALETTE_POINTER)?)?;
    let palette = if palette_pointer >= ROM_HALF {
        Some(read.palette(RomAddress::new(bank, palette_pointer))?)
    } else {
        None
    };
    Ok(Species { palette })
}

pub fn import(rom: Lorom<'_>) -> Result<Actors, Refused> {
    let rows = PLACES
        .iter()
        .map(|place| {
            Ok(types::keyed::Row {
                key: place.id,
                value: species_palette(rom, place)?,
            })
        })
        .collect::<Result<Vec<_>, Refused>>()?;
    let species =
        types::keyed::Table::new(rows).map_err(|_| Refused::new("species keys", Why::Layout))?;
    Ok(Actors {
        species,
        common: Reader::new(rom, "common sprite palette").palette(COMMON)?,
        flash: Reader::new(rom, "flashing enemy palette").palette(FLASH)?,
        ceres_doors: crate::palette::ceres_doors(rom)?,
        beacon: beacon(rom)?,
        ceres_ridley: ceres_ridley_colours(rom)?,
        ceres_tail_worth: ceres_tail_worth(rom)?,
        ceres_door_radius: door_radius(rom)?,
    })
}

fn door_radius(rom: Lorom<'_>) -> Result<types::Radius, Refused> {
    let read = Reader::new(rom, "Ceres door species");
    let door = CERES_DOOR_PLACE.address();
    let [x, y] = read.word_array(read.advance(door, 8)?)?;
    Ok(types::Pair {
        x: Wrapping(x),
        y: Wrapping(y),
    })
}

pub fn attached_ridley_door(rom: Lorom<'_>) -> Result<Spritemap, Refused> {
    Reader::new(rom, "Ceres Ridley attached door").spritemap(RomAddress::new(0xa6, 0xa329))
}

fn ceres_tail_worth(rom: Lorom<'_>) -> Result<u16, Refused> {
    let read = Reader::new(rom, "Ceres Ridley tail hit worth");
    let code = read.array::<7>(TAIL_WORTH_LOAD)?;
    match code {
        [LOAD, low, high, store @ ..] => stored_worth(read, [low, high], store),
        _ => Err(read.refused(Why::Unknown)),
    }
}

fn stored_worth(read: Reader<'_>, bytes: [u8; 2], store: [u8; 4]) -> Result<u16, Refused> {
    if store == TAIL_WORTH_STORE {
        Some(u16::from_le_bytes(bytes))
            .filter(|&worth| worth <= MOST_WORTH)
            .ok_or_else(|| read.refused(Why::Range))
    } else {
        Err(read.refused(Why::Unknown))
    }
}

const MOST_WORTH: u16 = 0x7fff;

fn beacon_set<const SHADE_BYTES: usize>(
    read: Reader<'_>,
    row: &[u8],
) -> Result<[Colour; BeaconColours::SHADES], Refused> {
    let shades = row
        .first_chunk::<SHADE_BYTES>()
        .ok_or_else(|| read.refused(Why::Layout))?;
    crate::art::colours(shades).ok_or_else(|| read.refused(Why::Range))
}

fn beacon(rom: Lorom<'_>) -> Result<BeaconColours, Refused> {
    const ROW_BYTES: usize = 16;
    const SHADE_BYTES: usize = 2 * BeaconColours::SHADES;
    let read = Reader::new(rom, "shaft beacon palettes");
    let rows = read.records::<ROW_BYTES>(BEACON, BeaconColours::STEPS)?;
    let sets = rows
        .iter()
        .map(|row| beacon_set::<SHADE_BYTES>(read, row))
        .collect::<Result<Vec<[Colour; BeaconColours::SHADES]>, Refused>>()?;
    Ok(BeaconColours {
        sets: sets.try_into().map_err(|_| read.refused(Why::Layout))?,
    })
}

pub fn room_population(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<PopulationEntry>, Refused> {
    let population = crate::enemy::population(rom, at)?;
    let entries = population
        .placements
        .into_iter()
        .map(population_entry)
        .collect::<Result<Vec<PopulationEntry>, Refused>>()?;
    match entries
        .iter()
        .filter(|e| e.family == ActorFamily::Ridley)
        .nth(1)
    {
        Some(_) => Err(Refused::new("Ceres Ridley placements", Why::Layout)),
        None => Ok(entries),
    }
}

fn other_family(key: SpeciesKey, parameters: [u16; 2]) -> Result<ActorFamily, Refused> {
    let SpeciesId(species) =
        species_id(key).ok_or_else(|| Refused::new("population species", Why::Unknown))?;
    Ok(ActorFamily::Other {
        species: world::Species(species),
        parameters,
    })
}

fn population_entry(placed: crate::enemy::Placement) -> Result<PopulationEntry, Refused> {
    let family = match placed.species {
        CERES_DOOR_PLACE => ceres_door_kind(placed.parameter_1)
            .ok_or_else(|| Refused::new("Ceres door kind", Why::Unknown))?,
        CERES_RIDLEY_PLACE => ActorFamily::Ridley,
        CERES_STEAM_PLACE => ActorFamily::Vent(vent_mount(placed.parameter_1)?),
        key => other_family(key, [placed.parameter_1, placed.parameter_2])?,
    };
    Ok(PopulationEntry {
        family,
        place: Pair {
            x: Wrapping(placed.x),
            y: Wrapping(placed.y),
        },
    })
}

fn species_id(key: SpeciesKey) -> Option<SpeciesId> {
    PLACES
        .iter()
        .find(|entry| entry.pointer == key)
        .map(|entry| entry.id)
}

fn vent_mount(parameter: u16) -> Result<VentMount, Refused> {
    match parameter {
        0 => Ok(VentMount::Facing(VentFacing::Up)),
        1 => Ok(VentMount::Facing(VentFacing::Left)),
        2 => Ok(VentMount::Facing(VentFacing::Down)),
        3 => Ok(VentMount::Facing(VentFacing::Right)),
        4 => Ok(VentMount::ShaftLeft),
        5 => Ok(VentMount::ShaftRight),
        _ => Err(Refused::new("Ceres steam vent direction", Why::Unknown)),
    }
}

const fn ceres_door_kind(parameter: u16) -> Option<ActorFamily> {
    match parameter {
        0 => Some(ActorFamily::Door(Side::Right)),
        1 => Some(ActorFamily::Door(Side::Left)),
        2 => Some(ActorFamily::ShaftOverlay),
        3 => Some(ActorFamily::RidleyDoor),
        4 => Some(ActorFamily::ShaftDoor),
        5 => Some(ActorFamily::GetawayWall(Side::Left)),
        6 => Some(ActorFamily::GetawayWall(Side::Right)),
        _ => None,
    }
}

fn graphics_species(read: Reader<'_>, at: RomAddress) -> Result<Option<SpeciesKey>, Refused> {
    match read.word(at)? {
        END_OF_SET => Ok(None),
        key => Ok(Some(SpeciesKey(key))),
    }
}

struct SetEntry {
    species: SpeciesKey,
    place: RomAddress,
}

struct SetWalk {
    start: RomAddress,
    last: Option<RomAddress>,
}

impl SetWalk {
    const fn new(start: RomAddress) -> Self {
        Self { start, last: None }
    }

    fn turn(&mut self, read: Reader<'_>) -> Option<Result<SetEntry, Refused>> {
        self.next_entry(read).transpose()
    }

    fn next_entry(&mut self, read: Reader<'_>) -> Result<Option<SetEntry>, Refused> {
        let place = match self.last {
            Some(last) => read.advance(last, ENTRY_BYTES)?,
            None => self.start,
        };
        self.last = Some(place);
        Ok(graphics_species(read, place)?.map(|species| SetEntry { species, place }))
    }
}

fn graphics(read: Reader<'_>, entry: Result<SetEntry, Refused>) -> Result<EnemyGraphics, Refused> {
    let SetEntry { species, place } = entry?;
    let id = species_id(species).ok_or_else(|| read.refused(Why::Unknown))?;
    let [row, _] = read.word(read.advance(place, 2)?)?.to_le_bytes();
    Ok(EnemyGraphics {
        species: id,
        row: SpriteSet::new(row).ok_or_else(|| read.refused(Why::Range))?,
    })
}

pub fn graphics_set(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<EnemyGraphics>, Refused> {
    let read = Reader::new(rom, "enemy graphics set");
    std::iter::repeat(())
        .scan(SetWalk::new(at), |walk, ()| walk.turn(read))
        .map(|entry| graphics(read, entry))
        .collect()
}

enum TilePlacement {
    Packed,
    Assigned,
}

struct GraphicsTransfer {
    placement: TilePlacement,
    payload_bytes: u16,
    arrival_advance: u16,
}

impl GraphicsTransfer {
    const fn from_word(word: u16) -> Self {
        let placement = if word & FIXED_TILE_PLACEMENT == 0 {
            TilePlacement::Packed
        } else {
            TilePlacement::Assigned
        };
        Self {
            placement,
            payload_bytes: word & !FIXED_TILE_PLACEMENT,
            arrival_advance: word,
        }
    }
}

const STARTING_TILES: &str = "starting enemy tile set";

struct StartingTiles {
    next: u16,
}

impl StartingTiles {
    fn patch(
        &mut self,
        rom: Lorom<'_>,
        entry: Result<SetEntry, Refused>,
        sheets: &mut EnemySheets,
    ) -> Result<EnemyTilePatch, Refused> {
        let read = Reader::new(rom, STARTING_TILES);
        let SetEntry {
            species: species_key,
            place,
        } = entry?;
        let species = crate::enemy::species(rom, species_key)?;
        let row = read.word(read.advance(place, 2)?)?;
        let transfer = GraphicsTransfer::from_word(species.graphics.tile_bytes);
        let source = enemy_sheet(read, species, transfer.payload_bytes, sheets)?;
        let first_byte = match transfer.placement {
            TilePlacement::Assigned => (row & 0x3000) >> 3,
            TilePlacement::Packed => self.next,
        };
        let types::bounded::Sum { value, carry: _ } =
            types::bounded::add_words(self.next, transfer.arrival_advance);
        self.next = value.get();
        Ok(EnemyTilePatch {
            first_sheet_tile: TileRef(first_byte / TILE_BYTES),
            source,
        })
    }
}

pub(crate) fn starting_enemy_tiles(
    rom: Lorom<'_>,
    at: RomAddress,
    sheets: &mut EnemySheets,
) -> Result<Vec<EnemyTilePatch>, Refused> {
    const PACKED_BYTE_START: u16 = 0x800;
    let read = Reader::new(rom, STARTING_TILES);
    if let Entry::Vacant(entry) = sheets.entry(EnemyTileSource::Common) {
        let _ = entry.insert(read.sheet(COMMON_TILES, Depth::Four, COMMON_TILE_COUNT)?);
    }
    let common = EnemyTilePatch {
        first_sheet_tile: TileRef(0),
        source: EnemyTileSource::Common,
    };
    let mut tiles = StartingTiles {
        next: PACKED_BYTE_START,
    };
    let species = std::iter::repeat(())
        .scan(SetWalk::new(at), |walk, ()| walk.turn(read))
        .map(|entry| tiles.patch(rom, entry, sheets));
    std::iter::once(Ok(common)).chain(species).collect()
}

const DOOR_TILES: &str = "door enemy tile set";

struct DoorTiles {
    next: usize,
}

impl DoorTiles {
    fn upload(
        &mut self,
        rom: Lorom<'_>,
        entry: Result<SetEntry, Refused>,
        sheets: &mut EnemySheets,
    ) -> Result<DoorEnemyTiles, Refused> {
        let read = Reader::new(rom, DOOR_TILES);
        let SetEntry {
            species: species_key,
            place,
        } = entry?;
        let species = crate::enemy::species(rom, species_key)?;
        let transfer = GraphicsTransfer::from_word(species.graphics.tile_bytes);
        let source = enemy_sheet(read, species, transfer.payload_bytes, sheets)?;
        let first_tile = match transfer.placement {
            TilePlacement::Assigned => {
                usize::from((read.word(read.advance(place, 2)?)? >> 4) & 0x0f00) / TILE_WORDS
            }
            TilePlacement::Packed => self.packed(transfer.payload_bytes),
        };
        Ok(DoorEnemyTiles {
            first_sprite_tile: TileRef(
                u16::try_from(first_tile).map_err(|_| read.refused(Why::Range))?,
            ),
            source,
        })
    }

    fn packed(&mut self, payload_bytes: u16) -> usize {
        let first = self.next;
        self.next = self
            .next
            .saturating_add(usize::from(payload_bytes / TILE_BYTES));
        first
    }
}

pub(crate) fn door_enemy_tiles(
    rom: Lorom<'_>,
    at: RomAddress,
    sheets: &mut EnemySheets,
) -> Result<Vec<DoorEnemyTiles>, Refused> {
    const PACKED_TILE_START: usize = 0x100;
    let read = Reader::new(rom, DOOR_TILES);
    let mut tiles = DoorTiles {
        next: PACKED_TILE_START,
    };
    std::iter::repeat(())
        .scan(SetWalk::new(at), |walk, ()| walk.turn(read))
        .map(|entry| tiles.upload(rom, entry, sheets))
        .collect()
}

fn enemy_sheet(
    read: Reader<'_>,
    species: crate::enemy::Species,
    payload_bytes: u16,
    sheets: &mut EnemySheets,
) -> Result<EnemyTileSource, Refused> {
    let source = EnemyTileSource::Species(
        species_id(species.key).ok_or_else(|| read.refused(Why::Unknown))?,
    );
    if let Entry::Vacant(sheet) = sheets.entry(source) {
        let byte_count = usize::from(payload_bytes);
        let bytes = read.bytes(species.graphics.tiles.address, byte_count)?;
        let _ = sheet.insert(
            crate::art::sheet(bytes, Depth::Four).ok_or_else(|| read.refused(Why::Layout))?,
        );
    }
    Ok(source)
}

fn eye_steps(rom: Lorom<'_>) -> Result<Vec<[Colour; 3]>, Refused> {
    let eye_sets: Vec<[Colour; 3]> =
        colour_sets(Reader::new(rom, "Ceres Ridley eye colours"), EYE_SETS)?;
    let space = usize::from(EYE_SETS.offset.saturating_sub(EYE_STEPS.offset));
    let read = Reader::new(rom, "Ceres Ridley eye steps");
    let bytes = read.bytes(EYE_STEPS, space)?;
    let end = bytes
        .iter()
        .position(|&step| step == END_OF_STEPS)
        .ok_or_else(|| read.refused(Why::Layout))?;
    bytes
        .iter()
        .take(end)
        .map(|&step| eye_sets.get(usize::from(step)).copied())
        .collect::<Option<Vec<[Colour; 3]>>>()
        .filter(|steps| !steps.is_empty())
        .ok_or_else(|| read.refused(Why::Layout))
}

fn wall_position(walls: Reader<'_>, at: RomAddress) -> Result<Pair<Wrapping<u16>>, Refused> {
    Ok(Pair {
        x: Wrapping(walls.word(walls.advance(at, 2)?)?),
        y: Wrapping(walls.word(walls.advance(at, 4)?)?),
    })
}

fn ceres_ridley_colours(rom: Lorom<'_>) -> Result<CeresRidleyColours, Refused> {
    let [glow1, glow2, glow3, rest] = baby_sets().into_array();
    let eye_steps = eye_steps(rom)?;
    let walls = Reader::new(rom, "Ceres Ridley getaway walls");
    let baby_palette = walls.record("Ceres baby palette");
    Ok(CeresRidleyColours {
        getaway: Getaway {
            left_wall: wall_position(walls, GETAWAY_LEFT)?,
            right_wall: wall_position(walls, GETAWAY_RIGHT)?,
            body_colours: Reader::new(rom, "Ceres getaway body colours").colours(GETAWAY_BODY)?,
            wall_colours: Reader::new(rom, "Ceres getaway wall colours").colours(GETAWAY_WALLS)?,
        },
        eye_steps,
        body_sets: colour_sets(Reader::new(rom, "Ceres Ridley body colours"), BODY_SETS)?,
        door: Reader::new(rom, "Ceres Ridley door palette").palette(RIDLEY_ROOM)?,
        baby: baby_palette.palette(baby_palette.advance(RIDLEY_ROOM, ROW_BYTES)?)?,
        rest: Reader::new(rom, "Ceres baby resting colours").colours(rest)?,
        glow1: Reader::new(rom, "Ceres baby first glow").colours(glow1)?,
        glow2: Reader::new(rom, "Ceres baby second glow").colours(glow2)?,
        glow3: Reader::new(rom, "Ceres baby third glow").colours(glow3)?,
    })
}

fn colour_sets<const N: usize>(
    read: Reader<'_>,
    at: RomAddress,
) -> Result<Vec<[Colour; N]>, Refused> {
    (0..FADE_SETS)
        .map(|set| read.colours(read.advance(at, N.saturating_mul(2).saturating_mul(set))?))
        .collect()
}

#[cfg(test)]
mod tests;
