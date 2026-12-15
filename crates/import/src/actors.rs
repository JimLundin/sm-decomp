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
    CeresDoorPlacement, CeresRidleyPlacement, CeresVentPlacement, DoorEntry, OtherActorPlacement,
    Pair, Side, VentFacing, VentMount,
};
use data::id::SpeciesId;
use data::spritemap::Spritemap;
use std::num::Wrapping;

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

const CERES_DOOR_PLACE: u16 = 0xe23f;
const CERES_RIDLEY_PLACE: u16 = 0xe13f;
const CERES_STEAM_PLACE: u16 = 0xe1ff;
const SPECIES_BANK: u8 = 0xa0;
const PALETTE_POINTER: usize = 2;
const PALETTE_BANK: usize = 0x0c;
const END_OF_SET: u16 = 0xffff;
const ENTRY_BYTES: usize = 4;
const COMMON: RomAddress = RomAddress::new(0x9a, 0x81a0);
const FLASH: RomAddress = RomAddress::new(0x9a, 0xfc00);
const BEACON: RomAddress = RomAddress::new(0xa6, 0xf871);
const RIDLEY_ROOM: RomAddress = RomAddress::new(0xa6, 0xe16f);
const BABY_SETS: [RomAddress; 4] = [
    RomAddress::new(0xa6, 0xe1f1),
    RomAddress::new(0xa6, 0xe20f),
    RomAddress::new(0xa6, 0xe22d),
    RomAddress::new(0xa6, 0xe24b),
];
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
            let palette = if pointer >= ROM_HALF {
                Some(read.palette(RomAddress::new(bank, pointer))?)
            } else {
                None
            };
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

pub fn attached_ridley_door(rom: Lorom<'_>) -> Result<Spritemap, Refused> {
    Reader::new(rom, "Ceres Ridley attached door").spritemap(RomAddress::new(0xa6, 0xa329))
}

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

const MOST_WORTH: u16 = 0x7fff;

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

pub fn ceres_ridley(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<Option<CeresRidleyPlacement>, Refused> {
    let ridley = SpeciesKey(CERES_RIDLEY_PLACE);
    let mut placed = crate::enemy::population(rom, at)?
        .placements
        .into_iter()
        .enumerate()
        .filter(|(_, placed)| placed.species == ridley)
        .map(|(slot, placed)| CeresRidleyPlacement {
            slot,
            position: Pair {
                x: Wrapping(placed.x),
                y: Wrapping(placed.y),
            },
        });
    let first = placed.next();
    if placed.next().is_some() {
        return Err(Refused::new("Ceres Ridley placements", Why::Layout));
    }
    Ok(first)
}

pub fn other_actors(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<OtherActorPlacement>, Refused> {
    let ceres = [CERES_DOOR_PLACE, CERES_RIDLEY_PLACE, CERES_STEAM_PLACE].map(SpeciesKey);
    crate::enemy::population(rom, at)?
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placed)| !ceres.contains(&placed.species))
        .map(|(slot, placed)| {
            Ok(OtherActorPlacement {
                slot,
                species: species_id(placed.species)
                    .ok_or_else(|| Refused::new("population species", Why::Unknown))?,
                position: Pair {
                    x: Wrapping(placed.x),
                    y: Wrapping(placed.y),
                },
                parameters: [placed.parameter_1, placed.parameter_2],
            })
        })
        .collect()
}

fn species_id(key: SpeciesKey) -> Option<SpeciesId> {
    PLACES
        .iter()
        .find(|(_, pointer)| SpeciesKey(*pointer) == key)
        .map(|&(id, _)| id)
}

pub fn ceres_vents(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<CeresVentPlacement>, Refused> {
    crate::enemy::population(rom, at)?
        .placements
        .iter()
        .enumerate()
        .filter(|(_, placed)| placed.species == SpeciesKey(CERES_STEAM_PLACE))
        .map(|(slot, placed)| {
            let mount = match placed.parameter_1 {
                0 => VentMount::Facing(VentFacing::Up),
                1 => VentMount::Facing(VentFacing::Left),
                2 => VentMount::Facing(VentFacing::Down),
                3 => VentMount::Facing(VentFacing::Right),
                4 => VentMount::ShaftLeft,
                5 => VentMount::ShaftRight,
                _ => return Err(Refused::new("Ceres steam vent direction", Why::Unknown)),
            };
            Ok(CeresVentPlacement {
                slot,
                mount,
                position: Pair {
                    x: Wrapping(placed.x),
                    y: Wrapping(placed.y),
                },
            })
        })
        .collect()
}

const fn ceres_door_kind(parameter: u16) -> Option<DoorEntry> {
    match parameter {
        0 => Some(DoorEntry::Door(Side::Right)),
        1 => Some(DoorEntry::Door(Side::Left)),
        2 => Some(DoorEntry::Overlay),
        3 => Some(DoorEntry::RidleyDoor),
        4 => Some(DoorEntry::ShaftDoor),
        5 => Some(DoorEntry::GetawayWall(Side::Left)),
        6 => Some(DoorEntry::GetawayWall(Side::Right)),
        _ => None,
    }
}

pub fn graphics_set(rom: Lorom<'_>, at: RomAddress) -> Result<Vec<EnemyGraphics>, Refused> {
    let read = Reader::new(rom, "enemy graphics set");
    let mut set = Vec::new();
    let mut place = at;
    loop {
        let species = read.word(place)?;
        if species == END_OF_SET {
            return Ok(set);
        }
        let id = species_id(SpeciesKey(species)).ok_or_else(|| read.refused(Why::Unknown))?;
        let [row, _] = read.word(read.advance(place, 2)?)?.to_le_bytes();
        set.push(EnemyGraphics {
            species: id,
            row: SpriteRow::new(row).ok_or_else(|| read.refused(Why::Range))?,
        });
        place = read.advance(place, ENTRY_BYTES)?;
    }
}

pub fn starting_enemy_tiles(
    rom: Lorom<'_>,
    at: RomAddress,
) -> Result<Vec<EnemyTilePatch>, Refused> {
    let read = Reader::new(rom, "starting enemy tile set");
    let common = read.bytes(RomAddress::new(0x9a, 0xea00), 0x200)?;
    let mut patches = Vec::from([EnemyTilePatch {
        offset: 0,
        bytes: common.to_vec(),
    }]);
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
            0x6000 | usize::from((read.word(read.advance(place, 2)?)? >> 4) & 0x0f00)
        };
        uploads.push(DoorEnemyTiles {
            to,
            words: pairs.iter().copied().map(u16::from_le_bytes).collect(),
        });
        place = read.advance(place, ENTRY_BYTES)?;
    }
}

fn ceres_ridley_colours(rom: Lorom<'_>) -> Result<CeresRidleyColours, Refused> {
    let [rest, glow1, glow2, glow3] = BABY_SETS;
    let eye_sets: Vec<EyeShades> =
        colour_sets(Reader::new(rom, "Ceres Ridley eye colours"), EYE_SETS)?;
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
