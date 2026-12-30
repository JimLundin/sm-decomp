use crate::assets::art::{Colour, ROW_COLOURS, RowColours, TileRef, TileSheet};
use crate::assets::registry::{Names, Registered, Registry};
use crate::id::SpeciesId;
use actors::colour::PaletteOwners;
use actors::warning::picture::WarningPalette;
pub use render::SpriteSet;
use render::colour_effects::{BrokenContent, ColourEffect, Ending};
use render::{ActorOwner, ActorSet, ColourBand, ColourOwner, OwnerSets, TileSet};
use rooms::loader::SpeciesRow;
use std::collections::BTreeMap;

pub const MORPH_BALL_EYE: SpeciesId = SpeciesId(0);
pub const ELEVATOR: SpeciesId = SpeciesId(1);
pub const BRINSTAR_FACE_BLOCK: SpeciesId = SpeciesId(2);
pub const SUPER_SIDEHOPPER: SpeciesId = SpeciesId(3);
pub const CERES_DOOR: SpeciesId = SpeciesId(4);
pub const CERES_RIDLEY: SpeciesId = SpeciesId(5);
pub const SIDEHOPPER: SpeciesId = SpeciesId(6);
pub const GEEGA: SpeciesId = SpeciesId(7);
pub const ZOOMER: SpeciesId = SpeciesId(8);
pub const ROACH: SpeciesId = SpeciesId(9);

pub const SPECIES: Registry<SpeciesId> = {
    let registry = Registry::new(&[
        Registered {
            key: MORPH_BALL_EYE,
            name: "Morph Ball Eye",
        },
        Registered {
            key: ELEVATOR,
            name: "Elevator",
        },
        Registered {
            key: BRINSTAR_FACE_BLOCK,
            name: "Blue Brinstar Face Block",
        },
        Registered {
            key: SUPER_SIDEHOPPER,
            name: "Super Sidehopper",
        },
        Registered {
            key: CERES_DOOR,
            name: "Ceres Door",
        },
        Registered {
            key: CERES_RIDLEY,
            name: "Ceres Ridley",
        },
        Registered {
            key: SIDEHOPPER,
            name: "Sidehopper",
        },
        Registered {
            key: GEEGA,
            name: "Geega",
        },
        Registered {
            key: ZOOMER,
            name: "Zoomer",
        },
        Registered {
            key: ROACH,
            name: "Roach",
        },
    ]);
    assert!(
        matches!(registry.names(), Names::Unique),
        "duplicate registry name"
    );
    registry
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DrawingDepths {
    pub overlay: render::sprite::SpriteActorDepth,
    pub vent: render::sprite::SpriteActorDepth,
    pub ridley: render::sprite::SpriteActorDepth,
}

pub const BASE_COLOURS: OwnerSets = OwnerSets {
    beam: SpriteSet::of::<6>(),
    suit: SpriteSet::of::<4>(),
    flashing: SpriteSet::FIRST,
    common: SpriteSet::of::<5>(),
    actors_by_number: Vec::new(),
};

pub const CERES_OWNERS: PaletteOwners = PaletteOwners {
    doors: ActorOwner(0),
    his_door: ActorOwner(1),
    baby: ActorOwner(2),
    ridley: ActorOwner(3),
    flyby: ActorOwner(4),
    wall_tiles: ActorOwner(5),
    ridley_species: species_owner(CERES_RIDLEY),
};
pub const BEACON_OWNER: ActorOwner = ActorOwner(6);
const SPECIES_START: u16 = 10;

#[must_use]
pub const fn warning_owner(palette: WarningPalette) -> ActorOwner {
    match palette {
        WarningPalette::HeadingText => ActorOwner(7),
        WarningPalette::English => ActorOwner(8),
        WarningPalette::Japanese => ActorOwner(9),
    }
}

const fn species_owner(SpeciesId(number): SpeciesId) -> ActorOwner {
    ActorOwner(SPECIES_START.strict_add(number))
}

pub struct RoomColours {
    pub owner_sets: OwnerSets,
    pub species: Vec<SpeciesRow>,
}

fn assign(
    sets: &mut OwnerSets,
    ActorOwner(number): ActorOwner,
    set: ActorSet,
) -> Option<ColourOwner> {
    let entry = sets.actors_by_number.get_mut(usize::from(number))?;
    match entry.replace(set) {
        Some(old) if old != set => None,
        _ => Some(ColourOwner::Actor(ActorOwner(number))),
    }
}

fn species_row(
    sets: &mut OwnerSets,
    EnemyGraphics { species, row }: EnemyGraphics,
) -> Option<SpeciesRow> {
    let _ = SPECIES.name(species)?;
    let SpeciesId(number) = species;
    let owner = assign(sets, species_owner(species), ActorSet::Sprite(row))?;
    Some(SpeciesRow {
        species: actors::Species(number),
        owner,
    })
}

#[must_use]
pub fn room_colours(enemies: &[EnemyGraphics]) -> Option<RoomColours> {
    let mut owner_sets = BASE_COLOURS;
    let count = usize::from(SPECIES_START).strict_add(SPECIES.count());
    owner_sets.actors_by_number.resize(count, None);
    let tile = |row| TileSet::new(row).map(ActorSet::Tile);
    let owners = CERES_OWNERS;
    let sprite = ActorSet::Sprite;
    let _ = assign(&mut owner_sets, owners.doors, sprite(SpriteSet::of::<7>()))?;
    let _ = assign(
        &mut owner_sets,
        owners.his_door,
        sprite(SpriteSet::of::<2>()),
    )?;
    let _ = assign(&mut owner_sets, owners.baby, sprite(SpriteSet::of::<3>()))?;
    let _ = assign(&mut owner_sets, owners.ridley, sprite(SpriteSet::of::<7>()))?;
    let _ = assign(&mut owner_sets, owners.flyby, tile(FLYBY_TILE_ROW)?)?;
    let _ = assign(&mut owner_sets, owners.wall_tiles, tile(GETAWAY_TILE_ROW)?)?;
    let _ = assign(&mut owner_sets, BEACON_OWNER, tile(BEACON_TILE_ROW)?)?;
    for palette in [
        WarningPalette::HeadingText,
        WarningPalette::English,
        WarningPalette::Japanese,
    ] {
        let _ = assign(
            &mut owner_sets,
            warning_owner(palette),
            tile(palette.number())?,
        )?;
    }
    let species = enemies
        .iter()
        .map(|&enemy| species_row(&mut owner_sets, enemy))
        .collect::<Option<_>>()?;
    Some(RoomColours {
        owner_sets,
        species,
    })
}

const BEACON_TILE_ROW: u8 = 2;
const FLYBY_TILE_ROW: u8 = 5;
const GETAWAY_TILE_ROW: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnemyGraphics {
    pub species: SpeciesId,
    pub row: SpriteSet,
}

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum EnemyTileSource {
    Common,
    Species(SpeciesId),
}

pub type EnemySheets = BTreeMap<EnemyTileSource, TileSheet>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnemyTilePatch {
    pub first_sheet_tile: TileRef,
    pub source: EnemyTileSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DoorEnemyTiles {
    pub first_sprite_tile: TileRef,
    pub source: EnemyTileSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Species {
    pub id: SpeciesId,
    pub palette: Option<RowColours>,
}

const VISIBLE_ROW_COLOURS: usize = ROW_COLOURS - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CeresDoorColours {
    pub calm: [Colour; VISIBLE_ROW_COLOURS],
    pub escape: [Colour; VISIBLE_ROW_COLOURS],
}

impl Default for CeresDoorColours {
    fn default() -> Self {
        Self {
            calm: std::array::repeat(Colour::BLACK),
            escape: std::array::repeat(Colour::BLACK),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeaconColours {
    pub sets: [[Colour; Self::SHADES]; Self::STEPS],
}

impl Default for BeaconColours {
    fn default() -> Self {
        Self {
            sets: std::array::repeat(std::array::repeat(Colour::BLACK)),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Beacon(ColourEffect<ColourBand>);

impl Beacon {
    #[must_use]
    pub const fn program(&self) -> &ColourEffect<ColourBand> {
        &self.0
    }
}

impl BeaconColours {
    pub const STEPS: usize = 8;
    pub const SHADES: usize = 6;
    const SLOT: usize = 9;
    pub const FIRST: usize = 41;

    pub fn effect(&self) -> Result<Beacon, BrokenContent> {
        let band = ColourBand::within_set(BEACON_OWNER, Self::SLOT, Self::SHADES)
            .ok_or(BrokenContent::PastLastColour)?;
        ColourEffect::samples(
            band,
            self.sets.iter().map(|set| set.to_vec()),
            Ending::Repeat,
        )
        .map(Beacon)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CeresRidleyColours {
    pub door: RowColours,
    pub baby: RowColours,
    pub rest: [Colour; VISIBLE_ROW_COLOURS],
    pub glow1: [Colour; VISIBLE_ROW_COLOURS],
    pub glow2: [Colour; VISIBLE_ROW_COLOURS],
    pub glow3: [Colour; VISIBLE_ROW_COLOURS],
    pub eye_steps: Vec<[Colour; 3]>,
    pub body_sets: Vec<[Colour; 11]>,
    pub getaway: Getaway,
}

impl Default for CeresRidleyColours {
    fn default() -> Self {
        Self {
            door: RowColours::BLACK,
            baby: RowColours::BLACK,
            rest: std::array::repeat(Colour::BLACK),
            glow1: std::array::repeat(Colour::BLACK),
            glow2: std::array::repeat(Colour::BLACK),
            glow3: std::array::repeat(Colour::BLACK),
            eye_steps: Vec::new(),
            body_sets: Vec::new(),
            getaway: Getaway::default(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Getaway {
    pub left_wall: types::Pair<types::Px>,
    pub right_wall: types::Pair<types::Px>,
    pub body_colours: [Colour; 15],
    pub wall_colours: [Colour; 8],
}

impl Default for Getaway {
    fn default() -> Self {
        let unset = types::Pair {
            x: types::Px::default(),
            y: types::Px::default(),
        };
        Self {
            left_wall: unset,
            right_wall: unset,
            body_colours: std::array::repeat(Colour::BLACK),
            wall_colours: std::array::repeat(Colour::BLACK),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Actors {
    pub species: Vec<Species>,
    pub common: RowColours,
    pub flash: RowColours,
    pub ceres_doors: CeresDoorColours,
    pub beacon: BeaconColours,
    pub ceres_ridley: CeresRidleyColours,
    pub ceres_tail_worth: u16,
    pub ceres_door_radius: types::Radius,
}

impl Default for Actors {
    fn default() -> Self {
        Self {
            species: Vec::new(),
            common: RowColours::BLACK,
            flash: RowColours::BLACK,
            ceres_doors: CeresDoorColours::default(),
            beacon: BeaconColours::default(),
            ceres_ridley: CeresRidleyColours::default(),
            ceres_tail_worth: 0,
            ceres_door_radius: actors::door::REFERENCE_DOOR_RADIUS,
        }
    }
}

impl Actors {
    pub(super) fn validate_registry(&self) -> Result<(), SpeciesId> {
        for id in SPECIES.ids() {
            let _ = self.species(id).filter(|row| row.id == id).ok_or(id)?;
        }
        match self.species.get(SPECIES.count()) {
            Some(row) => Err(row.id),
            None => Ok(()),
        }
    }

    #[must_use]
    pub fn population_rules(&self) -> actors::population::rules::Rules {
        actors::population::rules::Rules {
            door_radii: enum_map::EnumMap::from_array(std::array::repeat(self.ceres_door_radius)),
            ..actors::population::rules::Rules::default()
        }
    }

    #[must_use]
    pub fn species(&self, SpeciesId(id): SpeciesId) -> Option<&Species> {
        self.species.get(usize::from(id))
    }
}
