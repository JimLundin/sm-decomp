//! The importer: the colours of the sprites other than hers from the ROM, and the species a
//! room's version loads, the only code that knows where the original keeps them.
//!
//! A species' header names its palette; the graphics set a room state names lists the species
//! it loads, each with the sprite palette row it draws with there. The common sprites' and
//! the flashing enemies' palettes sit at fixed places, and the Ceres doors' two colour sets
//! beside their species' code. A room state's enemy population places the Ceres doors.

use crate::enemy::SpeciesKey;
use crate::reader::{Reader, Refused, Why};
use crate::rom::{Lorom, RomAddress};
use data::assets::actors::{
    Actors, BLUE_BRINSTAR_FACE_BLOCK, BeaconColours, CERES_DOOR, CERES_RIDLEY, CeresRidleyColours,
    DoorEnemyTiles, ELEVATOR, EnemyGraphics, EnemyTilePatch, EyeShades, GEEGA, Getaway,
    MORPH_BALL_EYE, ROACH, SIDEHOPPER, SUPER_SIDEHOPPER, Species, SpriteRow, ZOOMER,
};
use data::assets::art::{Colour, ROW_COLOURS};
use data::assets::world::{
    CeresDoorKind, CeresDoorPlacement, CeresVentFacing, CeresVentPlacement, Pair, Side,
};
use data::id::SpeciesId;
use data::spritemap::Spritemap;
use std::num::Wrapping;

/// The original's place for each registered species, in id order: its header's pointer in the
/// species bank, which a graphics set names it by.
const PLACES: [(SpeciesId, u16); 10] = [
    (MORPH_BALL_EYE, 0xe6bf),
    (ELEVATOR, 0xd73f),
    (BLUE_BRINSTAR_FACE_BLOCK, 0xea7f),
    (SUPER_SIDEHOPPER, 0xd9bf),
    (CERES_DOOR, CERES_DOOR_PLACE),
    (CERES_RIDLEY, CERES_RIDLEY_PLACE),
    (SIDEHOPPER, 0xd93f),
    (GEEGA, 0xf253),
    (ZOOMER, 0xdcff),
    (ROACH, 0xd87f),
];

/// The Ceres doors' header, which their placements name them by.
const CERES_DOOR_PLACE: u16 = 0xe23f;
/// Ceres Ridley's header, which his placement names him by.
const CERES_RIDLEY_PLACE: u16 = 0xe13f;
/// The Ceres steam vent's header, which its placements name it by.
const CERES_STEAM_PLACE: u16 = 0xe1ff;
/// The species headers' bank.
const SPECIES_BANK: u8 = 0xa0;
/// Where a header holds its palette's pointer, and its bank.
const PALETTE_POINTER: usize = 2;
const PALETTE_BANK: usize = 0x0c;
/// The word that ends a graphics set in place of a species.
const END_OF_SET: u16 = 0xffff;
/// The bytes of a graphics set's entry: the species' pointer and its palette word.
const ENTRY_BYTES: usize = 4;
/// The common sprites' palette and the flashing enemies' white palette.
const COMMON: RomAddress = RomAddress::new(0x9a, 0x81a0);
const FLASH: RomAddress = RomAddress::new(0x9a, 0xfc00);
/// The Ceres shaft beacon's colour sets.
const BEACON: RomAddress = RomAddress::new(0xa6, 0xf871);
/// Ridley's room's two palette rows in Ceres, the door's own and the baby's.
const RIDLEY_ROOM: RomAddress = RomAddress::new(0xa6, 0xe16f);
/// The baby's colour sets: at rest, then the glow's three.
const BABY_SETS: [RomAddress; 4] = [
    RomAddress::new(0xa6, 0xe1f1),
    RomAddress::new(0xa6, 0xe20f),
    RomAddress::new(0xa6, 0xe22d),
    RomAddress::new(0xa6, 0xe24b),
];
/// Ridley's eye's steps, a byte each naming one of the eye's colour sets, up to the byte that
/// ends them; the eye's colour sets follow.
const EYE_STEPS: RomAddress = RomAddress::new(0xa6, 0xe269);
const END_OF_STEPS: u8 = 0xff;
/// The eye's colour sets, each of 3 colours.
const EYE_SETS: RomAddress = RomAddress::new(0xa6, 0xe2aa);
/// The body's colour sets, each of 11 colours, in the order it shows them.
const BODY_SETS: RomAddress = RomAddress::new(0xa6, 0xe30a);
/// Backdrop palettes and the enemy placements for the getaway's two walls.
const GETAWAY_BODY: RomAddress = RomAddress::new(0xa6, 0xa9e3);
const GETAWAY_WALLS: RomAddress = RomAddress::new(0xa6, 0xaa01);
const GETAWAY_LEFT: RomAddress = RomAddress::new(0xa6, 0xaa2f);
const GETAWAY_RIGHT: RomAddress = RomAddress::new(0xa6, 0xaa3f);
/// Ceres Ridley's set-up's load of his tail's hit worth (`$A6:A216`), and the store after it
/// that holds it where his tail's hit reads it (`$7E:7838`): his species header's contact damage
/// is his body's, not his tail's.
const TAIL_WORTH_LOAD: RomAddress = RomAddress::new(0xa6, 0xa216);
const LOAD: u8 = 0xa9;
const TAIL_WORTH_STORE: [u8; 4] = [0x8f, 0x38, 0x78, 0x7e];
/// How many colour sets the eye and the body each have.
const FADE_SETS: usize = 16;
/// Where a bank's ROM half starts.
const ROM_HALF: u16 = 0x8000;
/// The bytes of a palette row: a word a colour.
const ROW_BYTES: usize = 2 * ROW_COLOURS;

/// Every registered species' palette, the shared sprite palettes, the Ceres doors' colours and
/// Ceres Ridley's, and his tail's hit worth.
///
/// # Errors
///
/// Refuses a table outside the image, an invalid eye colour step, and an unknown tail attack
/// or its hit worth outside the supported energy range.
pub fn import(rom: Lorom<'_>) -> Result<Actors, Refused> {
    let species = PLACES
        .iter()
        .map(|&(id, pointer)| {
            let name = format!("species {} palette", id.0);
            let read = Reader::new(rom, &name);
            let header = RomAddress::new(SPECIES_BANK, pointer);
            let [bank, _] = read
                .word(read.advance(header, PALETTE_BANK)?)?
                .to_le_bytes();
            let pointer = read.word(read.advance(header, PALETTE_POINTER)?)?;
            // A pointer outside a bank's ROM half names no palette of the species' own.
            let palette = (pointer >= ROM_HALF)
                .then(|| read.palette(RomAddress::new(bank, pointer)))
                .transpose()?;
            Ok(Species { id, palette })
        })
        .collect::<Result<_, Refused>>()?;
    Ok(Actors {
        species,
        common: Reader::new(rom, "common sprite palette").palette(COMMON)?,
        flash: Reader::new(rom, "flashing enemy palette").palette(FLASH)?,
        ceres_doors: crate::palette::ceres_doors(rom)?,
        beacon: beacon(rom)?,
        ceres_ridley: ceres_ridley_colours(rom)?,
        ceres_tail_worth: ceres_tail_worth(rom)?,
    })
}

/// Import the closed door drawn with Ridley in his room.
///
/// # Errors
/// An incomplete spritemap returns an address error.
pub fn attached_ridley_door(rom: Lorom<'_>) -> Result<Spritemap, Refused> {
    Reader::new(rom, "Ceres Ridley attached door").spritemap(RomAddress::new(0xa6, 0xa329))
}

/// The whole energy Ceres Ridley's tail's hit is worth: the operand of his set-up's load, read
/// only where that load and the store after it are the ones expected, and only up to the most
/// whole energy, [`MOST_WORTH`].
fn ceres_tail_worth(rom: Lorom<'_>) -> Result<u16, Refused> {
    let read = Reader::new(rom, "Ceres Ridley tail hit worth");
    let code = read.bytes(TAIL_WORTH_LOAD, 7)?;
    match code {
        [LOAD, low, high, store @ ..] if *store == TAIL_WORTH_STORE => {
            Some(u16::from_le_bytes([*low, *high]))
                .filter(|&worth| worth <= MOST_WORTH)
                .ok_or_else(|| read.refused(Why::Range))
        }
        _ => Err(read.refused(Why::Unknown)),
    }
}

/// The most whole energy a hit can be worth: Health's whole energy runs 0..=32767.
const MOST_WORTH: u16 = 0x7fff;

/// The shaft beacon's colour sets: its table holds a row of eight colours for each step, whose
/// first six are the step's set.
fn beacon(rom: Lorom<'_>) -> Result<BeaconColours, Refused> {
    const ROW_BYTES: usize = 16;
    const SHADE_BYTES: usize = 2 * BeaconColours::SHADES;
    let read = Reader::new(rom, "shaft beacon palettes");
    let bytes = read.bytes(BEACON, ROW_BYTES * BeaconColours::STEPS)?;
    let mut sets = [[Colour::BLACK; BeaconColours::SHADES]; BeaconColours::STEPS];
    for (set, row) in sets.iter_mut().zip(bytes.as_chunks::<ROW_BYTES>().0) {
        let shades = row
            .first_chunk::<SHADE_BYTES>()
            .ok_or_else(|| read.refused(Why::Layout))?;
        *set = crate::art::colours(shades).ok_or_else(|| read.refused(Why::Range))?;
    }
    Ok(BeaconColours { sets })
}

/// The Ceres door actors the enemy population at `at`, a room state's, places, in its order.
///
/// A door's first parameter names what it is: a door facing right or left, the shaft's door,
/// or an actor a later piece of the station models.
///
/// # Errors
///
/// Refuses unreadable populations and a first parameter that names no door kind.
pub fn ceres_doors(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<CeresDoorPlacement>, Refused> {
    let door = SpeciesKey(CERES_DOOR_PLACE);
    crate::enemy::population(rom, at)?
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placed)| placed.species == door)
        .map(|(slot, placed)| {
            Ok(CeresDoorPlacement {
                slot,
                kind: ceres_door_kind(placed.parameter_1)
                    .ok_or_else(|| Refused::new("Ceres door kind", Why::Unknown))?,
                position: Pair {
                    x: Wrapping(placed.x),
                    y: Wrapping(placed.y),
                },
            })
        })
        .collect()
}

/// Whether the enemy population at `at`, a room state's, places Ceres Ridley.
///
/// # Errors
///
/// Refuses a population that runs outside the image or its bank.
pub fn ceres_ridley(rom: Lorom<'_>, at: RomAddress) -> Result<bool, Refused> {
    let ridley = SpeciesKey(CERES_RIDLEY_PLACE);
    Ok(crate::enemy::population(rom, at)?
        .placements
        .iter()
        .any(|placed| placed.species == ridley))
}

/// The steam vents the room places, in enemy slot order.
///
/// # Errors
/// The population fails to decode or names an unknown vent direction.
pub fn ceres_vents(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<CeresVentPlacement>, Refused> {
    crate::enemy::population(rom, at)?
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placed)| placed.species == SpeciesKey(CERES_STEAM_PLACE))
        .map(|(slot, placed)| {
            let facing = match placed.parameter_1 {
                0 => CeresVentFacing::Up,
                1 => CeresVentFacing::Left,
                2 => CeresVentFacing::Down,
                3 => CeresVentFacing::Right,
                4 => CeresVentFacing::ShaftLeft,
                5 => CeresVentFacing::ShaftRight,
                _ => return Err(Refused::new("Ceres steam vent direction", Why::Unknown)),
            };
            Ok(CeresVentPlacement {
                slot,
                facing,
                position: Pair {
                    x: Wrapping(placed.x),
                    y: Wrapping(placed.y),
                },
            })
        })
        .collect()
}

/// What a Ceres door actor's first parameter names it: 2 is the shaft's overlay, 3 the door of
/// Ridley's room, and 5 and 6 the getaway's walls at his room's left and right.
const fn ceres_door_kind(parameter: u16) -> Option<CeresDoorKind> {
    match parameter {
        0 => Some(CeresDoorKind::Door(Side::Right)),
        1 => Some(CeresDoorKind::Door(Side::Left)),
        2 => Some(CeresDoorKind::ShaftOverlay),
        3 => Some(CeresDoorKind::RidleyDoor),
        4 => Some(CeresDoorKind::ShaftDoor),
        5 => Some(CeresDoorKind::GetawayWall(Side::Left)),
        6 => Some(CeresDoorKind::GetawayWall(Side::Right)),
        _ => None,
    }
}

/// The graphics set at `at`, a room state's: each species it loads, in order, with its row.
///
/// # Errors
///
/// [`Refused`] when the set runs outside the image, or names a species we have no id for
/// or a row past the eight.
pub fn graphics_set(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<EnemyGraphics>, Refused> {
    let read = Reader::new(rom, "enemy graphics set");
    let mut set = Vec::new();
    let mut place = at;
    loop {
        let species = read.word(place)?;
        if species == END_OF_SET {
            return Ok(set);
        }
        let id = PLACES
            .iter()
            .find_map(|&(id, pointer)| (pointer == species).then_some(id))
            .ok_or_else(|| read.refused(Why::Unknown))?;
        let [row, _] = read.word(read.advance(place, 2)?)?.to_le_bytes();
        set.push(EnemyGraphics {
            species: id,
            row: SpriteRow::new(row).ok_or_else(|| read.refused(Why::Range))?,
        });
        place = read.advance(place, ENTRY_BYTES)?;
    }
}

/// Import the common tiles and the writes named by this room's starting enemy set.
///
/// # Errors
/// A set entry or tile source outside the image is refused.
pub fn starting_enemy_tiles(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<Vec<EnemyTilePatch>, Refused> {
    let read = Reader::new(rom, "starting enemy tile set");
    let common = read.bytes(RomAddress::new(0x9a, 0xea00), 0x200)?;
    let mut patches = vec![EnemyTilePatch {
        offset: 0,
        bytes: common.to_vec(),
    }];
    let mut next = 0x800_u16;
    let mut place = at;
    loop {
        let key = read.word(place)?;
        if key == END_OF_SET {
            return Ok(patches);
        }
        let species = crate::enemy::species(rom, SpeciesKey(key))?;
        let row = read.word(read.advance(place, 2)?)?;
        let size = usize::from(species.tile_bytes & 0x7fff);
        let offset = if species.tile_bytes & 0x8000 == 0 {
            next
        } else {
            // The upper bits in the palette word select a reserved object tile slot.
            (row & 0x3000) >> 3
        };
        patches.push(EnemyTilePatch {
            offset: usize::from(offset),
            bytes: read.bytes(species.tiles, size)?.to_vec(),
        });
        next = next.wrapping_add(species.tile_bytes);
        place = read.advance(place, ENTRY_BYTES)?;
    }
}

/// Import the ordered object sheet transfers from the doorway's enemy set.
///
/// # Errors
/// The set and each species' even-sized sheet must be readable.
pub(crate) fn door_enemy_tiles(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<Vec<DoorEnemyTiles>, Refused> {
    let read = Reader::new(rom, "door enemy tile set");
    let mut uploads = Vec::new();
    let mut next = 0x7000_usize;
    let mut place = at;
    loop {
        let key = read.word(place)?;
        if key == END_OF_SET {
            return Ok(uploads);
        }
        let species = crate::enemy::species(rom, SpeciesKey(key))?;
        let bytes = read.bytes(species.tiles, usize::from(species.tile_bytes & 0x7fff))?;
        let (pairs, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(read.refused(Why::Layout));
        }
        let to = if species.tile_bytes & 0x8000 == 0 {
            let to = next;
            next = next.saturating_add(pairs.len());
            to
        } else {
            // Reserved uploads select their absolute VRAM slot from the palette word.
            0x6000 | usize::from((read.word(read.advance(place, 2)?)? >> 4) & 0x0f00)
        };
        uploads.push(DoorEnemyTiles {
            to,
            words: pairs.iter().copied().map(u16::from_le_bytes).collect(),
        });
        place = read.advance(place, ENTRY_BYTES)?;
    }
}

/// Ridley's room's colours in Ceres, the baby's four colour sets, each of colours 1 to 15, and
/// the sets his eye and his body fade in through, the eye's by its steps.
fn ceres_ridley_colours(rom: Lorom<'_>) -> Result<CeresRidleyColours, Refused> {
    let [rest, glow1, glow2, glow3] = BABY_SETS;
    let eye_sets: Vec<EyeShades> =
        colour_sets(Reader::new(rom, "Ceres Ridley eye colours"), EYE_SETS)?;
    // The steps and their end byte sit between the steps' start and the eye's sets.
    let space = usize::from(EYE_SETS.offset.saturating_sub(EYE_STEPS.offset));
    let read = Reader::new(rom, "Ceres Ridley eye steps");
    let bytes = read.bytes(EYE_STEPS, space)?;
    let end = bytes
        .iter()
        .position(|&step| step == END_OF_STEPS)
        .ok_or_else(|| read.refused(Why::Layout))?;
    let eye_steps = bytes
        .iter()
        .take(end)
        .map(|&step| eye_sets.get(usize::from(step)).copied())
        .collect::<Option<Vec<_>>>()
        .filter(|steps| !steps.is_empty())
        .ok_or_else(|| read.refused(Why::Layout))?;
    let read = read.record("Ceres Ridley getaway walls");
    let wall_position = |at| -> Result<_, Refused> {
        Ok(Pair {
            x: Wrapping(read.word(read.advance(at, 2)?)?),
            y: Wrapping(read.word(read.advance(at, 4)?)?),
        })
    };
    let baby_palette = read.record("Ceres baby palette");
    Ok(CeresRidleyColours {
        getaway: Getaway {
            left_wall: wall_position(GETAWAY_LEFT)?,
            right_wall: wall_position(GETAWAY_RIGHT)?,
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

/// The fade's [`FADE_SETS`] colour sets of `N` colours each, one after another from `at`.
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

// ROM sources for the data above, kept out of the public docs (the original's bank and RAM
// addresses): bank $A0 log, process enemy set `$A0:8D64`: a set's entry at `$B4:[$07D1]` is
// the species' header pointer (bank $A0) and a word whose low byte is the sprite palette
// row; the species' palette is 20h bytes at the header's `+2` pointer in its `+Ch` bank, set
// at target colours `$7E:C300 + 20h * row`. Bank $82 log, `$82:E139`: the common sprites'
// palette `$9A:81A0` to target sprite palette 5, the flashing enemies' `$9A:FC00` to sprite
// palette 0. The Ceres doors' sets are `crate::palette`'s. Bank $A6 log, the Ceres door
// overlay's beacon `$A6:F850`: the table `$A6:F871`, 8 rows of 8 colours (the step
// times 10h bytes), the first 6 of a row written to the
// palette buffer `$7E:C052` (colours 29h to 2Eh).
