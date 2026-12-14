use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::id::SpeciesId;

const SPECIES_BANK: u8 = 0xa0;
const HEADER_BYTES: usize = 0x40;
const PLACEMENT_BYTES: usize = 0x10;
const END_OF_POPULATION: u16 = 0xffff;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpeciesKey(pub u16);

impl SpeciesKey {
    pub const MORPH_BALL_EYE: Self = Self(0xe6bf);
    pub const ELEVATOR: Self = Self(0xd73f);
    pub const BLUE_BRINSTAR_FACE_BLOCK: Self = Self(0xea7f);

    #[must_use]
    pub const fn address(self) -> RomAddress {
        RomAddress::new(SPECIES_BANK, self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Behaviour {
    MorphBallEye,
    Elevator,
    FaceBlock,
}

pub const SLICE_ZERO_SPECIES: [(SpeciesKey, Behaviour); 3] = [
    (SpeciesKey::MORPH_BALL_EYE, Behaviour::MorphBallEye),
    (SpeciesKey::ELEVATOR, Behaviour::Elevator),
    (SpeciesKey::BLUE_BRINSTAR_FACE_BLOCK, Behaviour::FaceBlock),
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeciesMap {
    species: Vec<(SpeciesKey, Behaviour)>,
}

impl SpeciesMap {
    #[must_use]
    pub fn new(species: Vec<(SpeciesKey, Behaviour)>) -> Option<Self> {
        let distinct = species.iter().enumerate().all(|(index, (key, _))| {
            !species
                .iter()
                .take(index)
                .any(|(earlier, _)| earlier == key)
        });
        if !distinct || u16::try_from(species.len()).is_err() {
            return None;
        }
        Some(Self { species })
    }

    #[must_use]
    pub fn slice_zero() -> Self {
        Self {
            species: SLICE_ZERO_SPECIES.to_vec(),
        }
    }

    #[must_use]
    pub fn get(&self, key: SpeciesKey) -> Option<(SpeciesId, Behaviour)> {
        self.species
            .iter()
            .position(|&(known, _)| known == key)
            .and_then(|index| {
                let (_, behaviour) = *self.species.get(index)?;
                Some((SpeciesId(u16::try_from(index).ok()?), behaviour))
            })
    }

    pub fn iter(&self) -> impl Iterator<Item = (SpeciesKey, SpeciesId, Behaviour)> + '_ {
        self.species
            .iter()
            .zip(0_u16..)
            .map(|(&(key, behaviour), id)| (key, SpeciesId(id), behaviour))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Routine(pub RomAddress);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Routines {
    pub init: Routine,
    pub main: Routine,
    pub grapple: Routine,
    pub hurt: Routine,
    pub frozen: Routine,
    pub time_frozen: Routine,
    pub power_bomb: Routine,
    pub touch: Routine,
    pub shot: Routine,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Species {
    pub key: SpeciesKey,
    pub tile_bytes: u16,
    pub palette: RomAddress,
    pub health: u16,
    pub damage: u16,
    pub radius_x: u16,
    pub radius_y: u16,
    pub ai_bank: u8,
    pub hurt_flash: u8,
    pub cry: u16,
    pub boss: u16,
    pub parts: u16,
    pub routines: Routines,
    pub death_animation: u16,
    pub tiles: RomAddress,
    pub layer: u8,
    pub drops: u16,
    pub vulnerabilities: u16,
    pub name: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placement {
    pub species: SpeciesKey,
    pub x: u16,
    pub y: u16,
    pub init: u16,
    pub properties: u16,
    pub extra_properties: u16,
    pub parameter_1: u16,
    pub parameter_2: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Population {
    pub at: RomAddress,
    pub placements: Vec<Placement>,
    pub kill_quota: u8,
}

fn words<const N: usize, const W: usize>(bytes: [u8; N]) -> [u16; W] {
    std::array::from_fn(|index| {
        let low = bytes
            .get(index.wrapping_mul(2))
            .copied()
            .unwrap_or_default();
        let high = bytes
            .get(index.wrapping_mul(2).wrapping_add(1))
            .copied()
            .unwrap_or_default();
        u16::from_le_bytes([low, high])
    })
}

pub fn population(rom: Lorom<'_>, at: RomAddress) -> Result<Population, Refused> {
    let read = Reader::new(rom, "enemy population");
    let mut placements = Vec::new();
    let mut cursor = at;
    loop {
        let species = read.word(cursor)?;
        if species == END_OF_POPULATION {
            let quota_at = read.advance(cursor, 2)?;
            let kill_quota = read.byte(quota_at)?;
            return Ok(Population {
                at,
                placements,
                kill_quota,
            });
        }
        let [
            _,
            x,
            y,
            init,
            properties,
            extra_properties,
            parameter_1,
            parameter_2,
        ] = words::<PLACEMENT_BYTES, 8>(read.array(cursor)?);
        placements.push(Placement {
            species: SpeciesKey(species),
            x,
            y,
            init,
            properties,
            extra_properties,
            parameter_1,
            parameter_2,
        });
        cursor = read.advance(cursor, PLACEMENT_BYTES)?;
    }
}

pub fn species(rom: Lorom<'_>, key: SpeciesKey) -> Result<Species, Refused> {
    let read = Reader::new(rom, "enemy species header");
    let bytes: [u8; HEADER_BYTES] = read.array(key.address())?;
    let word: [u16; 32] = words(bytes);
    let at = |index: usize| word.get(index).copied().unwrap_or_default();
    let byte = |offset: usize| bytes.get(offset).copied().unwrap_or_default();
    let ai_bank = byte(0x0c);
    let routine = |index: usize| Routine(RomAddress::new(ai_bank, at(index)));
    Ok(Species {
        key,
        tile_bytes: at(0x00),
        palette: RomAddress::new(ai_bank, at(0x01)),
        health: at(0x02),
        damage: at(0x03),
        radius_x: at(0x04),
        radius_y: at(0x05),
        ai_bank,
        hurt_flash: byte(0x0d),
        cry: at(0x07),
        boss: at(0x08),
        parts: at(0x0a),
        routines: Routines {
            init: routine(0x09),
            main: routine(0x0c),
            grapple: routine(0x0d),
            hurt: routine(0x0e),
            frozen: routine(0x0f),
            time_frozen: routine(0x10),
            power_bomb: routine(0x14),
            touch: routine(0x18),
            shot: routine(0x19),
        },
        death_animation: at(0x11),
        tiles: crate::rom::address_from_long([byte(0x36), byte(0x37), byte(0x38)]),
        layer: byte(0x39),
        drops: at(0x1d),
        vulnerabilities: at(0x1e),
        name: at(0x1f),
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeciesTable {
    map: SpeciesMap,
    species: Vec<Species>,
}

impl SpeciesTable {
    pub fn load(rom: Lorom<'_>, map: SpeciesMap) -> Result<Self, Refused> {
        let species = map
            .iter()
            .map(|(key, _, _)| species(rom, key))
            .collect::<Result<_, _>>()?;
        Ok(Self { map, species })
    }

    #[must_use]
    pub const fn map(&self) -> &SpeciesMap {
        &self.map
    }

    #[must_use]
    pub fn get(&self, id: SpeciesId) -> Option<&Species> {
        self.species.get(usize::from(id.0))
    }
}

#[cfg(test)]
mod tests;
