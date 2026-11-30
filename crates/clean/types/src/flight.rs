use core::num;
use core::num::Wrapping;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;
use crate::{Colour, Fixed, Pair, Parts, ZERO, px};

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

const MAX_ZOOM: u16 = 32_767;
const MAX_FADE_FRAMES: u16 = 32_768;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angle(pub u8);

impl Angle {
    pub const SQUARE: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Zoom(u16);

impl Zoom {
    pub const NONE: Self = Self(0);
    pub const AT_SIZE: Self = Self(256);

    #[must_use]
    pub const fn new(zoom: u16) -> Option<Self> {
        if zoom <= MAX_ZOOM {
            Some(Self(zoom))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn shifted(self, by: i16) -> Self {
        let moved = self.0.saturating_add_signed(by);
        Self(if moved > MAX_ZOOM { MAX_ZOOM } else { moved })
    }
}

impl TryFrom<u16> for Zoom {
    type Error = &'static str;

    fn try_from(zoom: u16) -> Result<Self, Self::Error> {
        Self::new(zoom).ok_or("zoom must be 0 to 32,767")
    }
}

impl From<Zoom> for u16 {
    fn from(zoom: Zoom) -> Self {
        zoom.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plane {
    pub angle: Angle,
    pub zoom: Zoom,
    pub position: Place,
}

impl Plane {
    pub const CLEARED: Self = Self {
        angle: Angle::SQUARE,
        zoom: Zoom::NONE,
        position: ORIGIN,
    };
}

pub const ORIGIN: Place = Pair { x: ZERO, y: ZERO };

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

impl VortexLook {
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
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
    pub look: VortexLook,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelStep {
    pub keystroke: Keystroke,
    pub hold: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSetup {
    pub angle: Angle,
    pub zoom: Zoom,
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
    pub angle: Angle,
    pub plane: WholePlace,
    pub sprites: EnumMap<Drifter, Option<SpritePlacement>>,
    pub vortex: Option<SpritePlacement>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    pub setup: SceneSetup,
    pub turn: SceneTurn,
    pub label: Vec<LabelStep>,
    pub looks: SpriteLooks,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelProgress {
    pub step: usize,
    pub hold_left: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightStage {
    Starting,
    WaitingForMusic,
    RushingIn,
    FlyingAway,
    Label(LabelProgress),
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
    pub plane: Plane,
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
            plane: Plane::CLEARED,
            sprites: FlightSprites::default(),
            flash: Colour::BLACK,
            brightness: Brightness::DARK,
            fade_count: FadeFrames::ZERO,
        }
    }
}
