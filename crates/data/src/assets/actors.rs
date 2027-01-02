use crate::assets::art::{Colour, ROW_COLOURS, RowColours, TileRef, TileSheet};
use crate::id::SpeciesId;
use actors::colour::PaletteOwners;
use actors::warning::picture::WarningPalette;
pub use render::SpriteSet;
use render::colour_effects::{BrokenContent, ColourEffect, Ending};
use render::{ActorOwner, ActorSet, ColourBand, ColourOwner, OwnerSets, TileSet};
use rooms::loader::SpeciesRow;
use std::collections::BTreeMap;
use types::keyed::Table;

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
    ridley_species: ActorOwner(10),
};
pub const BEACON_OWNER: ActorOwner = ActorOwner(6);

#[must_use]
pub const fn warning_owner(palette: WarningPalette) -> ActorOwner {
    match palette {
        WarningPalette::HeadingText => ActorOwner(7),
        WarningPalette::English => ActorOwner(8),
        WarningPalette::Japanese => ActorOwner(9),
    }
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

struct SpeciesOwners {
    by_species: BTreeMap<SpeciesId, ActorOwner>,
}

impl SpeciesOwners {
    fn row(
        &mut self,
        sets: &mut OwnerSets,
        EnemyGraphics { species, row }: EnemyGraphics,
    ) -> Option<SpeciesRow> {
        let next = ActorOwner(u16::try_from(sets.actors_by_number.len()).ok()?);
        let owner = *self.by_species.entry(species).or_insert(next);
        if owner == next {
            sets.actors_by_number.push(None);
        }
        let SpeciesId(number) = species;
        let colour = assign(sets, owner, ActorSet::Sprite(row))?;
        Some(SpeciesRow {
            species: actors::Species(number),
            owner: colour,
        })
    }
}

#[must_use]
pub fn room_colours(enemies: &[EnemyGraphics]) -> Option<RoomColours> {
    let mut owner_sets = initial_room_sets()?;
    let mut owners = SpeciesOwners {
        by_species: BTreeMap::from([(CERES_RIDLEY, CERES_OWNERS.ridley_species)]),
    };
    let species = enemies
        .iter()
        .map(|&enemy| owners.row(&mut owner_sets, enemy))
        .collect::<Option<_>>()?;
    Some(RoomColours {
        owner_sets,
        species,
    })
}

fn initial_room_sets() -> Option<OwnerSets> {
    let mut owner_sets = BASE_COLOURS;
    let ActorOwner(ridley_species) = CERES_OWNERS.ridley_species;
    let count = usize::from(ridley_species).strict_add(1);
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
    Some(owner_sets)
}

const BEACON_TILE_ROW: u8 = 2;
const FLYBY_TILE_ROW: u8 = 5;
const GETAWAY_TILE_ROW: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnemyGraphics {
    pub species: SpeciesId,
    pub row: SpriteSet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EnemyTileSource {
    Common,
    Species(SpeciesId),
}

impl Ord for EnemyTileSource {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;
        match (self, other) {
            (Self::Common, Self::Common) => Ordering::Equal,
            (Self::Common, Self::Species(_)) => Ordering::Less,
            (Self::Species(_), Self::Common) => Ordering::Greater,
            (Self::Species(left), Self::Species(right)) => left.cmp(right),
        }
    }
}

impl PartialOrd for EnemyTileSource {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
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
    pub palette: Option<RowColours>,
}

const VISIBLE_ROW_COLOURS: usize = ROW_COLOURS - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct CeresDoorColours {
    pub calm: [Colour; VISIBLE_ROW_COLOURS],
    pub escape: [Colour; VISIBLE_ROW_COLOURS],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct BeaconColours {
    pub sets: [[Colour; Self::SHADES]; Self::STEPS],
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Getaway {
    pub left_wall: types::Pair<types::Px>,
    pub right_wall: types::Pair<types::Px>,
    pub body_colours: [Colour; 15],
    pub wall_colours: [Colour; 8],
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Actors {
    pub species: Table<SpeciesId, Species>,
    pub common: RowColours,
    pub flash: RowColours,
    pub ceres_doors: CeresDoorColours,
    pub beacon: BeaconColours,
    pub ceres_ridley: CeresRidleyColours,
    pub ceres_tail_worth: u16,
    pub ceres_door_radius: types::Radius,
}

impl Actors {
    #[must_use]
    pub fn population_rules(&self) -> actors::population::rules::Rules {
        actors::population::rules::Rules {
            door_radii: enum_map::EnumMap::from_array(std::array::repeat(self.ceres_door_radius)),
            ..actors::population::rules::Rules::default()
        }
    }

    #[must_use]
    pub fn species(&self, id: SpeciesId) -> Option<&Species> {
        self.species.get(id)
    }
}

#[cfg(test)]
mod tests;
