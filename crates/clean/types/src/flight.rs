use core::marker::PhantomData;
use core::num::Wrapping;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;
use crate::plane::{PlaneAngle, PlanePose, PlaneZoom};
use crate::program::{self, Cursor, Frames, Program};
use crate::{Colour, Fixed, Pair, Parts, px};

pub type WholePlace = Pair<i16>;

pub type Place = Pair<Fixed>;

#[must_use]
pub fn place_at(whole: WholePlace) -> Place {
    Pair {
        x: px(Wrapping(whole.x.cast_unsigned())),
        y: px(Wrapping(whole.y.cast_unsigned())),
    }
}

#[must_use]
pub fn whole_pixels(place: Place) -> WholePlace {
    Pair {
        x: place.x.pixel().0.cast_signed(),
        y: place.y.pixel().0.cast_signed(),
    }
}

const MAX_FADE_FRAMES: u16 = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RushSpeed(pub i16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drift(pub i32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpriteWrap {
    Wraps,
    RunsOn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Drifter {
    Station,
    SmallAsteroids,
    LargeAsteroids,
    DistantStars,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightSprite {
    RushingStars,
    Drifting(Drifter),
    Vortex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum VortexLook {
    First,
    Second,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarRush {
    pub place: Place,
    pub speed: RushSpeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftingSprite {
    pub place: Place,
    pub drift: Drift,
    pub wrap: SpriteWrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VortexSprite {
    pub motion: DriftingSprite,
    pub cursor: Option<Cursor>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FlightSprites {
    pub rushing_stars: Option<StarRush>,
    pub drifting: EnumMap<Drifter, Option<DriftingSprite>>,
    pub vortex: Option<VortexSprite>,
}

const LEAST_PIECE_X: i16 = -256;
const GREATEST_PIECE_X: i16 = 255;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(i16, i8)", into = "(i16, i8)")]
pub struct PieceOffset {
    x: i16,
    y: i8,
}

impl PieceOffset {
    #[must_use]
    pub const fn new(x: i16, y: i8) -> Option<Self> {
        if LEAST_PIECE_X <= x && x <= GREATEST_PIECE_X {
            Some(Self { x, y })
        } else {
            None
        }
    }

    #[must_use]
    pub const fn x(self) -> i16 {
        self.x
    }

    #[must_use]
    pub const fn y(self) -> i8 {
        self.y
    }
}

impl TryFrom<(i16, i8)> for PieceOffset {
    type Error = &'static str;

    fn try_from((x, y): (i16, i8)) -> Result<Self, Self::Error> {
        Self::new(x, y).ok_or("a piece's x offset must be -256 to 255")
    }
}

impl From<PieceOffset> for (i16, i8) {
    fn from(offset: PieceOffset) -> Self {
        (offset.x, offset.y)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Look(pub Vec<PieceOffset>);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteLooks {
    pub rushing_stars: Look,
    pub drifting: EnumMap<Drifter, Look>,
    pub vortex: EnumMap<VortexLook, Look>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelPlace {
    pub column: u16,
    pub row: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedLetter {
    pub letter: char,
    pub place: LabelPlace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keystroke {
    Letter(TypedLetter),
    Pause,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlightShows<T>(PhantomData<T>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoFlightAction {}

impl<T: program::Row> program::Family for FlightShows<T> {
    type Shows = T;
    type Hold = Frames;
    type Signal = NoFlightAction;
    type Spawn = NoFlightAction;
    type Own = NoFlightAction;
}

pub type LabelProgram = Program<FlightShows<Keystroke>>;
pub type VortexProgram = Program<FlightShows<VortexLook>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSetup {
    pub angle: PlaneAngle,
    pub zoom: PlaneZoom,
    pub plane: WholePlace,
    pub stars: WholePlace,
    pub speed: RushSpeed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePlacement {
    pub place: WholePlace,
    pub drift: Drift,
    pub wrap: SpriteWrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneTurn {
    pub angle: PlaneAngle,
    pub plane: WholePlace,
    pub sprites: EnumMap<Drifter, Option<SpritePlacement>>,
    pub vortex: Option<SpritePlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub origin: WholePlace,
    pub setup: SceneSetup,
    pub turn: SceneTurn,
    pub label: LabelProgram,
    pub vortex: VortexProgram,
    pub looks: SpriteLooks,
}

impl Scene {
    pub const SHIPPED_ORIGIN: WholePlace = Pair { x: 56, y: 24 };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightStage {
    Starting,
    WaitingForMusic,
    RushingIn,
    FlyingAway,
    Label(Cursor),
    FadingOut,
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FadeFrames(u16);

impl FadeFrames {
    pub const ZERO: Self = Self(0);
    pub const ONE: Self = Self(1);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= MAX_FADE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        match self.0.checked_sub(1) {
            Some(left) => Some(Self(left)),
            None => None,
        }
    }
}

impl TryFrom<u16> for FadeFrames {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("fade frames must be 0 to 32,768")
    }
}

impl From<FadeFrames> for u16 {
    fn from(frames: FadeFrames) -> Self {
        frames.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuneDelay(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicRequest {
    LoadCeresFlightTune(TuneDelay),
    PlayCeresFlightTune(TuneDelay),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub stage: FlightStage,
    pub pose: PlanePose,
    pub sprites: FlightSprites,
    pub flash: Colour,
    pub brightness: Brightness,
    pub fade_count: FadeFrames,
}

impl State {
    #[must_use]
    pub fn begins() -> Self {
        Self {
            stage: FlightStage::Starting,
            pose: PlanePose::CLEARED,
            sprites: FlightSprites::default(),
            flash: Colour::BLACK,
            brightness: Brightness::DARK,
            fade_count: FadeFrames::ZERO,
        }
    }
}
