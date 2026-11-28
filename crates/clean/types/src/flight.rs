//! The gunship's flight to Ceres: the scene's content and the State the flight carries from one
//! frame to the next, saved and restored whole.
//!
//! Positions are pixels with a fraction in 65,536ths (`Fixed`), x rightward and y downward, the
//! whole pixels signed 16-bit. Relations between content fields are the importer's.

use core::num;
use core::num::Wrapping;
use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::brightness::Brightness;
use crate::{Colour, Fixed, Pair, Parts, ZERO, px};

/// A whole-pixel place on the screen, signed: where content puts the plane or a sprite.
pub type WholePlace = Pair<i16>;

/// A place on the screen with fractions, each axis `Fixed`.
pub type Place = Pair<Fixed>;

/// The place at these whole pixels, fractions 0.
#[must_use]
pub fn place_at(whole: WholePlace) -> Place {
    Pair {
        x: px(Wrapping(whole.x.cast_unsigned())),
        y: px(Wrapping(whole.y.cast_unsigned())),
    }
}

/// The whole pixels of a place, signed 16-bit: its fractions dropped.
#[must_use]
pub fn whole_pixels(place: Place) -> WholePlace {
    Pair {
        x: place.x.pixel().0.cast_signed(),
        y: place.y.pixel().0.cast_signed(),
    }
}

/// The largest zoom.
const MAX_ZOOM: u16 = 32_767;
/// The longest the fade's count or rhythm runs, in frames.
const MAX_FADE_FRAMES: u16 = 32_768;

/// An angle of the plane, in 256ths of a turn, clockwise as the picture turns: every byte is
/// one. `0x20` is an eighth of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Angle(pub u8);

impl Angle {
    /// The plane square, not turned.
    pub const SQUARE: Self = Self(0);
}

/// The plane's zoom, in 256ths, 0 to 32,767: 256 shows the plane at its size, a larger zoom
/// shows it smaller.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct Zoom(u16);

impl Zoom {
    /// No zoom: the cleared plane's.
    pub const NONE: Self = Self(0);
    /// The plane shown at its size.
    pub const AT_SIZE: Self = Self(256);

    /// The zoom of this many 256ths, if it is 0 to 32,767.
    #[must_use]
    pub const fn new(zoom: u16) -> Option<Self> {
        if zoom <= MAX_ZOOM {
            Some(Self(zoom))
        } else {
            None
        }
    }

    /// Its 256ths.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// The zoom moved by `by` 256ths, held within 0 to 32,767.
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

/// The turning plane that shows the gunship: its angle, its zoom and its position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plane {
    /// How it is turned.
    pub angle: Angle,
    /// How large it looks.
    pub zoom: Zoom,
    /// Where it stands on the screen.
    pub position: Place,
}

impl Plane {
    /// The plane cleared: square, no zoom, at the screen's top-left corner `(0.0, 0.0)`.
    pub const CLEARED: Self = Self {
        angle: Angle::SQUARE,
        zoom: Zoom::NONE,
        position: ORIGIN,
    };
}

/// The screen's top-left corner, `(0.0, 0.0)`.
pub const ORIGIN: Place = Pair { x: ZERO, y: ZERO };

/// The rushing stars' speed, in 256ths of a px per frame, signed 16-bit: it wraps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RushSpeed(pub i16);

/// A sprite's sideways drift, in 65,536ths of a px per frame, signed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drift(pub i32);

/// Whether a drifting sprite's x comes back in on the other side of 512 px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SpriteWrap {
    /// Its whole pixels are taken modulo 512, 0 to 511.
    Wraps,
    /// Its whole pixels run on, signed 16-bit.
    RunsOn,
}

/// A sprite with one look that drifts sideways once the view has turned. The vortex drifts too,
/// but is held apart for its two looks (`VortexSprite`). Its order means nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Drifter {
    /// The station.
    Station,
    /// The small asteroids.
    SmallAsteroids,
    /// The large asteroids.
    LargeAsteroids,
    /// The distant stars.
    DistantStars,
}

/// A kind of sprite of the flight (`FlightSprite`): at most one of each is placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightSprite {
    /// The stars that streak past as the gunship rushes in.
    RushingStars,
    /// A drifting sprite with one look.
    Drifting(Drifter),
    /// The vortex, which drifts and flickers between its two looks.
    Vortex,
}

/// Which of its two pictures the vortex shows (`VortexLook`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum VortexLook {
    /// Its first: the look it shows on the frame it appears.
    First,
    /// Its second.
    Second,
}

impl VortexLook {
    /// The other look: the vortex's look on the next frame.
    #[must_use]
    pub const fn other(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

/// The rushing stars as they stand: their place and their speed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StarRush {
    /// Where they are.
    pub place: Place,
    /// How fast they and the plane move, down and to the right alike.
    pub speed: RushSpeed,
}

/// A drifting sprite as it stands: its place, its drift and its wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DriftingSprite {
    /// Where it is.
    pub place: Place,
    /// How far it moves sideways each frame.
    pub drift: Drift,
    /// Whether its x wraps across 0 to 511.
    pub wrap: SpriteWrap,
}

/// The vortex as it stands: drifting like the others, with the look it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct VortexSprite {
    /// Its place and its motion.
    pub motion: DriftingSprite,
    /// Which of its two pictures it shows.
    pub look: VortexLook,
}

/// The flight's sprites: the rushing stars, each drifting sprite and the vortex, each where it is
/// placed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FlightSprites {
    /// The rushing stars, while they are placed.
    pub rushing_stars: Option<StarRush>,
    /// Each drifting sprite with one look, where it is placed.
    pub drifting: EnumMap<Drifter, Option<DriftingSprite>>,
    /// The vortex, while it is placed.
    pub vortex: Option<VortexSprite>,
}

/// The least x offset of a piece from its sprite's place, in whole px.
const LEAST_PIECE_X: i16 = -256;
/// The greatest x offset of a piece from its sprite's place, in whole px.
const GREATEST_PIECE_X: i16 = 255;

/// How far a piece of a look lies from its sprite's place, in whole px: x −256 to 255, y −128
/// to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "(i16, i8)", into = "(i16, i8)")]
pub struct PieceOffset {
    x: i16,
    y: i8,
}

impl PieceOffset {
    /// The offset `(x, y)`, if x is −256 to 255 (every `i8` is a y).
    #[must_use]
    pub const fn new(x: i16, y: i8) -> Option<Self> {
        if LEAST_PIECE_X <= x && x <= GREATEST_PIECE_X {
            Some(Self { x, y })
        } else {
            None
        }
    }

    /// Its x, −256 to 255.
    #[must_use]
    pub const fn x(self) -> i16 {
        self.x
    }

    /// Its y, −128 to 127.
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

/// A sprite's look: its pieces in order, each by its offset from the sprite's place.
///
/// Each piece's picture, flips, size and colour row are the sprite drawing's, which pairs them
/// with the pieces the flight places by their order.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Look(pub Vec<PieceOffset>);

/// Each kind's look, as the scene gives them; the vortex has two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteLooks {
    /// The rushing stars' look.
    pub rushing_stars: Look,
    /// Each drifting sprite's look.
    pub drifting: EnumMap<Drifter, Look>,
    /// The vortex's two looks.
    pub vortex: EnumMap<VortexLook, Look>,
}

/// A place on the label's layer: its column and row.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelPlace {
    /// The column, from the left.
    pub column: u16,
    /// The row, from the top.
    pub row: u16,
}

/// A letter of the label and where it is typed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TypedLetter {
    /// The letter.
    pub letter: char,
    /// Its place on the label's layer.
    pub place: LabelPlace,
}

/// What a label's step types as it begins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Keystroke {
    /// A letter, typed at its place.
    Letter(TypedLetter),
    /// No letter: the step only holds.
    Pause,
}

/// One step of the label: what it types and how many frames it holds, 1 to 65,535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelStep {
    /// What it types as it begins.
    pub keystroke: Keystroke,
    /// Its hold, in frames.
    pub hold: num::NonZeroU16,
}

/// How the flight is made ready (`FlightIsMadeReady`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneSetup {
    /// The plane's angle.
    pub angle: Angle,
    /// The plane's zoom.
    pub zoom: Zoom,
    /// The plane's place.
    pub plane: WholePlace,
    /// The rushing stars' place.
    pub stars: WholePlace,
    /// The rushing stars' speed.
    pub speed: RushSpeed,
}

/// A sprite placed at the turn: its place, its drift and its wrap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePlacement {
    /// Where it is placed.
    pub place: WholePlace,
    /// How far it moves sideways each frame.
    pub drift: Drift,
    /// Whether its x wraps across 0 to 511.
    pub wrap: SpriteWrap,
}

/// How the view turns away (`ViewTurnsAway`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SceneTurn {
    /// The plane's angle.
    pub angle: Angle,
    /// The plane's whole pixels.
    pub plane: WholePlace,
    /// Each drifting sprite with one look placed, by its kind.
    pub sprites: EnumMap<Drifter, Option<SpritePlacement>>,
    /// The vortex, if the turn places it.
    pub vortex: Option<SpritePlacement>,
}

/// The flight's scene, in our format: how it is made ready, how it turns, the label in the
/// language the caller chose, and the sprites' looks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Scene {
    /// How it is made ready.
    pub setup: SceneSetup,
    /// How it turns.
    pub turn: SceneTurn,
    /// The label's steps, in order.
    pub label: Vec<LabelStep>,
    /// The sprites' looks.
    pub looks: SpriteLooks,
}

/// Where the label's typing has got to: its current step and the frames its hold has left,
/// 0 to 65,535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelProgress {
    /// The index of the current step, 0 the first.
    pub step: usize,
    /// The frames its hold has left.
    pub hold_left: u16,
}

/// Where the flight has got to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightStage {
    /// The first frame: the flight is yet to be made ready.
    Starting,
    /// In the dark, while the music is still queued.
    WaitingForMusic,
    /// The gunship rushes at the camera.
    RushingIn,
    /// The gunship flies away toward the station.
    FlyingAway,
    /// The station's view, the label typed, with where its typing has got to.
    Label(LabelProgress),
    /// The picture fades to black.
    FadingOut,
    /// The flight is over: the next frame starts the new game.
    Done,
}

/// A number of frames of the fade, 0 to 32,768: its count, or its rhythm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct FadeFrames(u16);

impl FadeFrames {
    /// No frames.
    pub const ZERO: Self = Self(0);
    /// One frame.
    pub const ONE: Self = Self(1);

    /// The frames, if they are 0 to 32,768.
    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames <= MAX_FADE_FRAMES {
            Some(Self(frames))
        } else {
            None
        }
    }

    /// Its frames.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    /// One frame fewer, or none if none is left.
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

/// How many frames audio waits before it carries out a music request, 0 to 65,535.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TuneDelay(pub u16);

/// What the flight asks audio to do with its tune (`MusicRequest`), each request with its delay.
/// Audio carries the requests out in the order the flight hands them over.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MusicRequest {
    /// Load the Ceres flight tune, after this delay.
    LoadCeresFlightTune(TuneDelay),
    /// Play the Ceres flight tune, after this delay.
    PlayCeresFlightTune(TuneDelay),
}

/// Everything the flight remembers from one frame to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Where the scene has got to, with the label's step while it is typed.
    pub stage: FlightStage,
    /// The turning plane that shows the gunship.
    pub plane: Plane,
    /// The sprites placed, with their motion.
    pub sprites: FlightSprites,
    /// The white flash on the screen's backdrop, each colour 0 to 31.
    pub flash: Colour,
    /// The screen's brightness.
    pub brightness: Brightness,
    /// The frames before the picture next darkens.
    pub fade_count: FadeFrames,
}

impl State {
    /// Spec: `FlightBegins`. The State the flight begins with as the intro's last page is done:
    /// yet to be made ready, the plane cleared, nothing placed, the flash black, the screen
    /// blanked at black and the fade's count 0. The flight's first frame makes it ready.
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
