use core::marker::PhantomData;
use core::num::Wrapping;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

pub use render::piece::PieceOffset;

use render::Colour;
use render::light::{FadeCount, ScreenLight};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom};
use types::program::{self, Cursor, Frames, Program};
use types::{Fixed, Pair, Parts, px};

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

impl<T: program::Row> program::Family for FlightShows<T> {
    type Shows = T;
    type Hold = Frames;
    type Signal = program::NoRow;
    type Spawn = program::NoRow;
    type Own = program::NoRow;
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
pub struct TuneDelay(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightMusic {
    LoadCeresFlightTune(TuneDelay),
    PlayCeresFlightTune(TuneDelay),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    pub stage: FlightStage,
    pub pose: PlanePose,
    pub sprites: FlightSprites,
    pub flash: Colour,
    pub brightness: ScreenLight,
    pub fade_count: FadeCount,
}

impl State {
    #[must_use]
    pub fn begins() -> Self {
        Self {
            stage: FlightStage::Starting,
            pose: PlanePose::CLEARED,
            sprites: FlightSprites::default(),
            flash: Colour::BLACK,
            brightness: ScreenLight::BLACK,
            fade_count: FadeCount::ZERO,
        }
    }
}
