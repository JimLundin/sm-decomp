use crate::assets::art::{Colour, ROW_COLOURS, RowColours, TileRef, TileSheet};
use crate::assets::registry::{Names, Registered, Registry};
use crate::id::SpeciesId;
use actors::shaft::lights::BeaconStep;
use std::collections::BTreeMap;
use types::bounded::Bounded;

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

#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(try_from = "u8")]
pub struct SpriteRow(Bounded<u8, 0, LAST_SPRITE_ROW>);

const LAST_SPRITE_ROW: u16 = 7;

impl SpriteRow {
    pub const ROWS: u8 = Self(Bounded::HIGHEST).get().saturating_add(1);
    pub const FLASH: Self = Self(Bounded::constant::<0>());
    pub const SUIT: Self = Self(Bounded::constant::<4>());
    pub const COMMON: Self = Self(Bounded::constant::<5>());
    pub const BEAM: Self = Self(Bounded::constant::<6>());
    pub const CERES_DOORS: Self = Self(Bounded::constant::<7>());
    pub const RIDLEY_DOOR: Self = Self(Bounded::constant::<2>());
    pub const BABY: Self = Self(Bounded::constant::<3>());
    pub const RIDLEY_SECOND: Self = Self(Bounded::constant::<1>());

    #[must_use]
    pub const fn new(row: u8) -> Option<Self> {
        match Bounded::<u8, 0, LAST_SPRITE_ROW>::new(row) {
            Some(value) => Some(Self(value)),
            None => None,
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0.get()
    }
}

impl TryFrom<u8> for SpriteRow {
    type Error = super::ContentRowError;

    fn try_from(row: u8) -> Result<Self, Self::Error> {
        Self::new(row).ok_or(super::ContentRowError::RowOutsidePalette)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct DrawingDepths {
    pub overlay: render::sprite::SpriteActorDepth,
    pub vent: render::sprite::SpriteActorDepth,
    pub ridley: render::sprite::SpriteActorDepth,
}

pub const FLYBY_TILE_ROW: u8 = 5;
pub const GETAWAY_TILE_ROW: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EnemyGraphics {
    pub species: SpeciesId,
    pub row: SpriteRow,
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

impl BeaconColours {
    pub const STEPS: usize = BeaconStep::COUNT;
    pub const SHADES: usize = 6;
    pub const FIRST: usize = 41;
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
