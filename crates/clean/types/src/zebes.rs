use core::num;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::colour_effects::ColourEffectRef;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileMapRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TileGraphicsRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpriteGraphicsRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpritePictureRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteRef(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PixelPoint {
    pub x: i16,
    pub y: i16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PageRefs {
    pub map: TileMapRef,
    pub graphics: TileGraphicsRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawingPages {
    pub flat: PageRefs,
    pub ship: PageRefs,
    pub ship_origin: PixelPoint,
    pub sprite_graphics: SpriteGraphicsRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlacedPicture {
    pub picture: SpritePictureRef,
    pub palette: PaletteRef,
    pub anchor: PixelPoint,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum StarField {
    First,
    Second,
    Third,
    Fourth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanetPictures {
    pub planet: PlacedPicture,
    pub star_fields: EnumMap<StarField, PlacedPicture>,
    pub last_field: StarField,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionHolds {
    pub hidden_lead: num::NonZeroU16,
    pub english_lead: num::NonZeroU16,
    pub full_caption: num::NonZeroU16,
    pub fading_caption: num::NonZeroU16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionContent {
    pub english: PlacedPicture,
    pub japanese: Option<PlacedPicture>,
    pub holds: CaptionHolds,
    pub brightening: ColourEffectRef,
    pub dimming: ColourEffectRef,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ZebesScene {
    pub pages: DrawingPages,
    pub planet: PlanetPictures,
    pub caption: CaptionContent,
    pub engine_accent: ColourEffectRef,
}

const FULL_LEVEL: u8 = 15;
const FIRST_LEVEL: u8 = 1;
const WIDEST_BLOCK: u8 = 9;
const SINGLE_PIXEL: u8 = 1;
const BEATS: u8 = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FlightView {
    MosaicPage,
    ShipAndSprites,
    SpritesOnly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct LitLevel(u8);

impl LitLevel {
    pub const FIRST: Self = Self(FIRST_LEVEL);
    pub const FULL: Self = Self(FULL_LEVEL);

    #[must_use]
    pub const fn new(level: u8) -> Option<Self> {
        if level >= FIRST_LEVEL && level <= FULL_LEVEL {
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

impl TryFrom<u8> for LitLevel {
    type Error = &'static str;

    fn try_from(level: u8) -> Result<Self, Self::Error> {
        Self::new(level).ok_or("a shown level is 1 through 15")
    }
}

impl From<LitLevel> for u8 {
    fn from(level: LitLevel) -> Self {
        level.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Brightness {
    Blanked,
    Shown(LitLevel),
}

impl Brightness {
    pub const FULL: Self = Self::Shown(LitLevel::FULL);

    #[must_use]
    pub fn brighter(self) -> Self {
        match self {
            Self::Blanked => Self::Shown(LitLevel::FIRST),
            Self::Shown(level) => {
                Self::Shown(LitLevel::new(level.get().saturating_add(1)).unwrap_or(LitLevel::FULL))
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct MosaicWidth(u8);

impl MosaicWidth {
    pub const SINGLE_PIXEL: Self = Self(SINGLE_PIXEL);
    pub const WIDEST: Self = Self(WIDEST_BLOCK);

    #[must_use]
    pub const fn new(pixels: u8) -> Option<Self> {
        if pixels >= SINGLE_PIXEL && pixels <= WIDEST_BLOCK {
            Some(Self(pixels))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }

    #[must_use]
    pub fn finer(self) -> Self {
        Self::new(self.0.saturating_sub(1)).unwrap_or(Self::SINGLE_PIXEL)
    }
}

impl TryFrom<u8> for MosaicWidth {
    type Error = &'static str;

    fn try_from(pixels: u8) -> Result<Self, Self::Error> {
        Self::new(pixels).ok_or("a mosaic block is 1 through 9 px wide")
    }
}

impl From<MosaicWidth> for u8 {
    fn from(width: MosaicWidth) -> Self {
        width.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subpixels {
    pub pixel: i16,
    pub fraction: u16,
}

impl Subpixels {
    #[must_use]
    pub const fn whole(pixel: i16) -> Self {
        Self { pixel, fraction: 0 }
    }

    #[must_use]
    pub const fn in_65536ths(self) -> i32 {
        let [low, high] = self.fraction.to_le_bytes();
        let [pixel_low, pixel_high] = self.pixel.to_le_bytes();
        i32::from_le_bytes([low, high, pixel_low, pixel_high])
    }

    #[must_use]
    pub const fn from_65536ths(position: i32) -> Self {
        let [low, high, pixel_low, pixel_high] = position.to_le_bytes();
        Self {
            pixel: i16::from_le_bytes([pixel_low, pixel_high]),
            fraction: u16::from_le_bytes([low, high]),
        }
    }

    #[must_use]
    pub const fn moved(self, by: i32) -> Self {
        Self::from_65536ths(self.in_65536ths().wrapping_add(by))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SubpixelPoint {
    pub x: Subpixels,
    pub y: Subpixels,
}

impl SubpixelPoint {
    #[must_use]
    pub const fn at(anchor: PixelPoint) -> Self {
        Self {
            x: Subpixels::whole(anchor.x),
            y: Subpixels::whole(anchor.y),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneAngle(pub u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneZoom(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanePose {
    pub angle: PlaneAngle,
    pub zoom: PlaneZoom,
    pub scroll: SubpixelPoint,
}

impl PlanePose {
    #[must_use]
    pub const fn new(angle: u8, zoom: u16, scroll: PixelPoint) -> Self {
        Self {
            angle: PlaneAngle(angle),
            zoom: PlaneZoom(zoom),
            scroll: SubpixelPoint::at(scroll),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpwardSpeed(pub u16);

impl UpwardSpeed {
    pub const AT_REST: Self = Self(0);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PictureMotion {
    pub position: SubpixelPoint,
    pub speed: UpwardSpeed,
}

impl PictureMotion {
    #[must_use]
    pub const fn placed(anchor: PixelPoint) -> Self {
        Self {
            position: SubpixelPoint::at(anchor),
            speed: UpwardSpeed::AT_REST,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum ScenePicture {
    Planet,
    Stars(StarField),
    English,
    Japanese,
}

pub type PlacedPictures = EnumMap<ScenePicture, Option<PictureMotion>>;

impl ZebesScene {
    #[must_use]
    pub fn picture(&self, which: ScenePicture) -> Option<PlacedPicture> {
        match which {
            ScenePicture::Planet => Some(self.planet.planet),
            ScenePicture::Stars(field) => Some(self.planet.star_fields[field]),
            ScenePicture::English => Some(self.caption.english),
            ScenePicture::Japanese => self.caption.japanese,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FadeWait {
    OneFrame,
    Elapsed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u8", into = "u8")]
pub struct QuarterBeat(u8);

impl QuarterBeat {
    pub const ON_BEAT: Self = Self(0);
    pub const AFTER_BEAT: Self = Self(1);

    #[must_use]
    pub const fn new(frames: u8) -> Option<Self> {
        if frames < BEATS {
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
    pub const fn next(self) -> Self {
        Self(self.0.wrapping_add(1).rem_euclid(BEATS))
    }
}

impl TryFrom<u8> for QuarterBeat {
    type Error = &'static str;

    fn try_from(frames: u8) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("the mosaic clock is 0 through 3")
    }
}

impl From<QuarterBeat> for u8 {
    fn from(beat: QuarterBeat) -> Self {
        beat.get()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CaptionAge(pub u16);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u16", into = "u16")]
pub struct HoldFrames(u16);

impl HoldFrames {
    pub const REFERENCE: Self = Self(REFERENCE_HOLD_FRAMES);

    #[must_use]
    pub const fn new(frames: u16) -> Option<Self> {
        if frames == 0 {
            None
        } else {
            Some(Self(frames))
        }
    }

    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }

    #[must_use]
    pub const fn counted_down(self) -> Option<Self> {
        Self::new(self.0.saturating_sub(1))
    }
}

impl TryFrom<u16> for HoldFrames {
    type Error = &'static str;

    fn try_from(frames: u16) -> Result<Self, Self::Error> {
        Self::new(frames).ok_or("a hold is 1 through 65,535 frames")
    }
}

impl From<HoldFrames> for u16 {
    fn from(hold: HoldFrames) -> Self {
        hold.get()
    }
}

const REFERENCE_HOLD_FRAMES: u16 = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtitleChoice {
    EnglishOnly,
    WithJapanese,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ZebesStage {
    Pending,
    Revealing { fade: FadeWait, beat: QuarterBeat },
    Caption { age: CaptionAge },
    Rightward,
    Banking,
    Leftward,
    Still { hold: HoldFrames },
    Sliding,
    Leaving,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ZebesState {
    pub stage: ZebesStage,
    pub view: FlightView,
    pub light: Brightness,
    pub mosaic: MosaicWidth,
    pub pose: PlanePose,
    pub pictures: PlacedPictures,
}

impl ZebesState {
    #[must_use]
    pub fn pending() -> Self {
        Self {
            stage: ZebesStage::Pending,
            view: FlightView::MosaicPage,
            light: Brightness::Blanked,
            mosaic: MosaicWidth::SINGLE_PIXEL,
            pose: PlanePose::new(0, 0, PixelPoint { x: 0, y: 0 }),
            pictures: PlacedPictures::default(),
        }
    }
}
