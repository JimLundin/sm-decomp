use core::num::Wrapping;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use render::Colour;
use render::SpriteSet;
use render::light::{FadeCount, ScreenLight};
use render::plane::{PlaneAngle, PlanePose, PlaneZoom, whole_pixel};
use render::sprite::SpriteFigure;
use types::program::clip::Clip;
use types::program::{Cursor, Program};
use types::{Fixed, Pair, px};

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
pub const fn whole_pixels(place: Place) -> WholePlace {
    Pair {
        x: whole_pixel(place.x),
        y: whole_pixel(place.y),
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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteLooks {
    pub rushing_stars: SpriteFigure,
    pub drifting: EnumMap<Drifter, SpriteFigure>,
    pub vortex: EnumMap<VortexLook, SpriteFigure>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteColourRows {
    pub rushing_stars: SpriteSet,
    pub drifting: EnumMap<Drifter, SpriteSet>,
    pub vortex: SpriteSet,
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
    pub engine_accent: render::colour_effects::ColourEffectRef,
    pub navigation_light: render::colour_effects::ColourEffectRef,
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
    pub label: Program<Clip<Keystroke>>,
    pub vortex: Program<Clip<VortexLook>>,
    pub looks: SpriteLooks,
    pub colours: SpriteColourRows,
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
