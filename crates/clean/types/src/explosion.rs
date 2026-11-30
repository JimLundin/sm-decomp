use core::num;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::colour_effects::ColourEffectRef;
use crate::plane::PlanePose;
use crate::program;
use crate::{Fixed, Pair, ZERO};

const BRIGHTEST: u8 = 15;
const OPENING_DARK_FRAMES: u8 = 9;
const LEFTMOST_COLUMN_OFFSET: i16 = -256;
const RIGHTMOST_COLUMN_OFFSET: i16 = 255;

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
pub struct HoldFrames(pub num::NonZeroU16);

impl HoldFrames {
    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        match num::NonZeroU16::new(self.0.get().saturating_sub(1)) {
            Some(left) => Some(Self(left)),
            None => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct LightLevel(u8);

impl LightLevel {
    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level >= 1 && level <= BRIGHTEST {
            Some(Self(level))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for LightLevel {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("a shown light level must be 1 to 15")
    }
}

impl From<LightLevel> for u8 {
    fn from(level: LightLevel) -> Self {
        level.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Light {
    Blanked,
    Shown(LightLevel),
}

impl Light {
    pub const FULL: Self = Self::Shown(LightLevel(BRIGHTEST));

    #[must_use]
    pub const fn brighter(self) -> Self {
        let level = match self {
            Self::Blanked => 0,
            Self::Shown(level) => level.0,
        };
        match LightLevel::new(level.saturating_add(1)) {
            Some(raised) => Self::Shown(raised),
            None => Self::FULL,
        }
    }

    #[must_use]
    pub const fn dimmer(self) -> Self {
        match self {
            Self::Blanked => Self::Blanked,
            Self::Shown(level) => match LightLevel::new(level.0.saturating_sub(1)) {
                Some(lowered) => Self::Shown(lowered),
                None => Self::Blanked,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FadeWait {
    NoFrame,
    OneFrame,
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
    pub light: Light,
    pub fade: FadeWait,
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
            light: Light::Blanked,
            fade: FadeWait::NoFrame,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "i16", into = "i16")]
pub struct ColumnOffset(i16);

impl ColumnOffset {
    #[must_use]
    pub const fn new(pixels: i16) -> Option<Self> {
        if pixels >= LEFTMOST_COLUMN_OFFSET && pixels <= RIGHTMOST_COLUMN_OFFSET {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> i16 {
        self.0
    }
}

impl TryFrom<i16> for ColumnOffset {
    type Error = &'static str;

    fn try_from(pixels: i16) -> Result<Self, Self::Error> {
        Self::new(pixels).ok_or("a piece's column offset must be -256 to 255 pixels")
    }
}

impl From<ColumnOffset> for i16 {
    fn from(offset: ColumnOffset) -> Self {
        offset.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PieceOffset {
    pub column: ColumnOffset,
    pub row: i8,
}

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
