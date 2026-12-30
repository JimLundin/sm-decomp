use crate::reader::{Reader, Refused};
use crate::rom::{Lorom, RomAddress};
use data::id::SpeciesId;

const SPECIES_BANK: u8 = 0xa0;
const PLACEMENT_BYTES: usize = 0x10;
const END_OF_POPULATION: u16 = 0xffff;
const SPECIES_HEADER_WORDS: usize = 32;
const FRONT_WORDS: usize = 26;
const PROGRAM_WORDS: usize = 14;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpeciesKey(pub u16);

impl SpeciesKey {
    pub const MORPH_BALL_EYE: Self = Self(0xe6bf);
    pub const ELEVATOR: Self = Self(0xd73f);
    pub const BRINSTAR_FACE_BLOCK: Self = Self(0xea7f);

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KnownSpecies {
    pub key: SpeciesKey,
    pub behaviour: Behaviour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MappedSpecies {
    pub key: SpeciesKey,
    pub id: SpeciesId,
    pub behaviour: Behaviour,
}

pub const SLICE_ZERO_SPECIES: [KnownSpecies; 3] = [
    KnownSpecies {
        key: SpeciesKey::MORPH_BALL_EYE,
        behaviour: Behaviour::MorphBallEye,
    },
    KnownSpecies {
        key: SpeciesKey::ELEVATOR,
        behaviour: Behaviour::Elevator,
    },
    KnownSpecies {
        key: SpeciesKey::BRINSTAR_FACE_BLOCK,
        behaviour: Behaviour::FaceBlock,
    },
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpeciesMap {
    species: Vec<KnownSpecies>,
}

impl SpeciesMap {
    #[must_use]
    pub fn new(species: Vec<KnownSpecies>) -> Option<Self> {
        if crate::has_ordinal_keys(
            &species
                .iter()
                .map(|known| known.key)
                .collect::<Vec<SpeciesKey>>(),
        ) {
            Some(Self { species })
        } else {
            None
        }
    }

    #[must_use]
    pub fn slice_zero() -> Self {
        Self {
            species: SLICE_ZERO_SPECIES.to_vec(),
        }
    }

    #[must_use]
    pub fn get(&self, key: SpeciesKey) -> Option<MappedSpecies> {
        self.iter().find(|mapped| mapped.key == key)
    }

    pub fn iter(&self) -> impl Iterator<Item = MappedSpecies> + '_ {
        self.species
            .iter()
            .zip(0..u16::MAX)
            .map(|(known, id)| known.with_id(SpeciesId(id)))
    }
}

impl KnownSpecies {
    const fn with_id(self, id: SpeciesId) -> MappedSpecies {
        MappedSpecies {
            key: self.key,
            id,
            behaviour: self.behaviour,
        }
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
pub struct SpeciesBody {
    pub health: u16,
    pub damage: u16,
    pub radius_x: u16,
    pub radius_y: u16,
    pub parts: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesTiles {
    pub address: RomAddress,
    pub layer: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesGraphics {
    pub tile_bytes: u16,
    pub palette: RomAddress,
    pub tiles: SpeciesTiles,
    pub hurt_flash: u8,
    pub death_animation: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpeciesAi {
    pub bank: u8,
    pub routines: Routines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Species {
    pub key: SpeciesKey,
    pub body: SpeciesBody,
    pub graphics: SpeciesGraphics,
    pub ai: SpeciesAi,
    pub cry: u16,
    pub boss: u16,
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

struct PopulationWalk {
    cursor: RomAddress,
}

impl PopulationWalk {
    fn step(&mut self, read: Reader<'_>) -> Result<Option<Placement>, Refused> {
        let species = read.word(self.cursor)?;
        if species == END_OF_POPULATION {
            Ok(None)
        } else {
            self.placement(read, species).map(Some)
        }
    }

    fn placement(&mut self, read: Reader<'_>, species: u16) -> Result<Placement, Refused> {
        let [
            _,
            x,
            y,
            init,
            properties,
            extra_properties,
            parameter_1,
            parameter_2,
        ] = read.word_array(self.cursor)?;
        self.cursor = read.advance(self.cursor, PLACEMENT_BYTES)?;
        Ok(Placement {
            species: SpeciesKey(species),
            x,
            y,
            init,
            properties,
            extra_properties,
            parameter_1,
            parameter_2,
        })
    }
}

pub fn population(rom: Lorom<'_>, at: RomAddress) -> Result<Population, Refused> {
    let read = Reader::new(rom, "enemy population");
    let mut walk = PopulationWalk { cursor: at };
    let placements = std::iter::repeat(())
        .scan(&mut walk, |state, ()| state.step(read).transpose())
        .collect::<Result<Vec<Placement>, Refused>>()?;
    let quota_at = read.advance(walk.cursor, 2)?;
    let kill_quota = read.byte(quota_at)?;
    Ok(Population {
        at,
        placements,
        kill_quota,
    })
}

pub fn species(rom: Lorom<'_>, key: SpeciesKey) -> Result<Species, Refused> {
    let read = Reader::new(rom, "enemy species header");
    let [
        front @ ..,
        _,
        tiles_offset,
        tiles_bank_and_layer,
        drops,
        vulnerabilities,
        name,
    ]: [u16; SPECIES_HEADER_WORDS] = read.word_array(key.address())?;
    let [tiles_low, tiles_high] = tiles_offset.to_le_bytes();
    let [tiles_bank, layer] = tiles_bank_and_layer.to_le_bytes();
    let tiles = SpeciesTiles {
        address: crate::rom::address_from_long([tiles_low, tiles_high, tiles_bank]),
        layer,
    };
    let Front {
        body,
        graphics,
        ai,
        cry,
        boss,
    } = front_words(front, tiles);
    Ok(Species {
        key,
        body,
        graphics,
        ai,
        cry,
        boss,
        drops,
        vulnerabilities,
        name,
    })
}

struct Front {
    body: SpeciesBody,
    graphics: SpeciesGraphics,
    ai: SpeciesAi,
    cry: u16,
    boss: u16,
}

struct Program {
    ai: SpeciesAi,
    death_animation: u16,
}

fn front_words(words: [u16; FRONT_WORDS], tiles: SpeciesTiles) -> Front {
    let [
        tile_bytes,
        palette,
        health,
        damage,
        radius_x,
        radius_y,
        bank_and_flash,
        cry,
        boss,
        init,
        parts,
        _,
        routine_words @ ..,
    ] = words;
    let [bank, hurt_flash] = bank_and_flash.to_le_bytes();
    let program = program_words(bank, init, routine_words);
    Front {
        body: SpeciesBody {
            health,
            damage,
            radius_x,
            radius_y,
            parts,
        },
        graphics: SpeciesGraphics {
            tile_bytes,
            palette: RomAddress::new(bank, palette),
            tiles,
            hurt_flash,
            death_animation: program.death_animation,
        },
        ai: program.ai,
        cry,
        boss,
    }
}

fn program_words(bank: u8, init: u16, words: [u16; PROGRAM_WORDS]) -> Program {
    let [
        main,
        grapple,
        hurt,
        frozen,
        time_frozen,
        death_animation,
        _,
        _,
        power_bomb,
        _,
        _,
        _,
        touch,
        shot,
    ] = words;
    let routine = |pointer| Routine(RomAddress::new(bank, pointer));
    Program {
        ai: SpeciesAi {
            bank,
            routines: Routines {
                init: routine(init),
                main: routine(main),
                grapple: routine(grapple),
                hurt: routine(hurt),
                frozen: routine(frozen),
                time_frozen: routine(time_frozen),
                power_bomb: routine(power_bomb),
                touch: routine(touch),
                shot: routine(shot),
            },
        },
        death_animation,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpeciesTable {
    map: SpeciesMap,
    species: Vec<Species>,
}

impl SpeciesTable {
    pub fn load(rom: Lorom<'_>, map: SpeciesMap) -> Result<Self, Refused> {
        let species = map
            .species
            .iter()
            .map(|known| species(rom, known.key))
            .collect::<Result<Vec<Species>, Refused>>()?;
        Ok(Self { map, species })
    }

    #[must_use]
    pub const fn map(&self) -> &SpeciesMap {
        &self.map
    }

    #[must_use]
    pub fn get(&self, SpeciesId(index): SpeciesId) -> Option<&Species> {
        self.species.get(usize::from(index))
    }
}

#[cfg(test)]
mod tests;
