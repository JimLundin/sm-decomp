use core::num;

use crate::hold::HoldFrames;
pub use crate::piece::PieceOffset;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};
use types::light::{FadeCount, ScreenLight};

use types::colour_effects::ColourEffectRef;
use types::plane::PlanePose;
use types::program;
use types::{Fixed, Pair, ZERO};

const OPENING_DARK_FRAMES: u8 = 9;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct DarkFrames(u8);

impl DarkFrames {
    pub const OPENING: Self = Self(OPENING_DARK_FRAMES);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames <= OPENING_DARK_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn one_fewer(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(left) => Some(Self(left)),
            None => None,
        }
    }
}

impl TryFrom<u8> for DarkFrames {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a dark wait must be 0 to 9 frames")
    }
}

impl From<DarkFrames> for u8 {
    fn from(frames: DarkFrames) -> Self {
        frames.get()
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
