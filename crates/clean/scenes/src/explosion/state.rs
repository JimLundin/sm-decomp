use core::num;

use crate::hold::HoldFrames;
use enum_map::{Enum, EnumMap};
use render::light::{FadeCount, ScreenLight};
pub use render::piece::PieceOffset;
use serde::{Deserialize, Serialize};

use render::colour_effects::ColourEffectRef;
use render::plane::PlanePose;
use types::bounded::Bounded;
use types::program;
use types::{Fixed, Pair, ZERO, bounded_quantity};

const OPENING_DARK_FRAMES: u16 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExplosionStage {
    Pending(DarkFrames),
    WaitingForMusic,
    Revealing,
    Station,
    Departing,
    Holding(HoldFrames),
    Dimming,
    Complete,
}

bounded_quantity! {
    pub struct DarkFrames(Bounded<u8, 0, OPENING_DARK_FRAMES>) as u8;
}

impl DarkFrames {
    pub const OPENING: Self = Self(Bounded::HIGHEST);

    #[must_use]
    pub const fn one_fewer(self) -> Option<Self> {
        Self::admitted(self.0.predecessor())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlaneView {
    Uninstalled,
    Station,
    Gunship,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PictureAge(pub u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum AsteroidField {
    Large,
    Small,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum BackdropFrame {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Enum, Serialize, Deserialize)]
pub enum BurstGroup {
    Final,
    First,
    Middle,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct BurstId {
    pub group: BurstGroup,
    pub occurrence: num::NonZeroU8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Burst {
    pub id: BurstId,
    pub cursor: program::Cursor,
    pub position: Pair<Fixed>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplosionState {
    pub stage: ExplosionStage,
    pub light: ScreenLight,
    pub fade: FadeCount,
    pub pose: PlanePose,
    pub view: PlaneView,
    pub age: PictureAge,
    pub asteroids: EnumMap<AsteroidField, Fixed>,
    pub bursts: Vec<Burst>,
}

impl ExplosionState {
    #[must_use]
    pub fn begun() -> Self {
        Self {
            stage: ExplosionStage::Pending(DarkFrames::OPENING),
            light: ScreenLight::BLACK,
            fade: FadeCount::ZERO,
            pose: PlanePose::CLEARED,
            view: PlaneView::Uninstalled,
            age: PictureAge(0),
            asteroids: EnumMap::from_fn(|_| ZERO),
            bursts: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArtSet(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpacePalette(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StationFlashStyle(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapDrawing(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingReference(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteDrawing {
    pub reference: DrawingReference,
    pub pieces: Vec<PieceOffset>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureColours(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsteroidContent {
    pub start: Pair<i16>,
    pub speed: Fixed,
    pub drawing: SpriteDrawing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackdropContent {
    pub place: Pair<i16>,
    pub drawings: EnumMap<BackdropFrame, SpriteDrawing>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkyContent {
    pub asteroids: EnumMap<AsteroidField, AsteroidContent>,
    pub backdrop: BackdropContent,
    pub palette: PictureColours,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum BurstShow {
    Blank,
    Drawing(SpriteDrawing),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BurstFamily;

impl program::Family for BurstFamily {
    type Shows = BurstShow;
    type Hold = program::Frames;
    type Signal = program::NoRow;
    type Spawn = program::NoRow;
    type Own = program::NoRow;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BurstTrack {
    pub program: program::Program<BurstFamily>,
    pub palette: PictureColours,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExplosionScene {
    pub art: ArtSet,
    pub space_palette: SpacePalette,
    pub navigation_light: ColourEffectRef,
    pub flash_style: StationFlashStyle,
    pub ship_front: MapDrawing,
    pub empty_drawing: MapDrawing,
    pub pivot: Pair<i16>,
    pub sky: SkyContent,
    pub tracks: EnumMap<BurstGroup, BurstTrack>,
}
