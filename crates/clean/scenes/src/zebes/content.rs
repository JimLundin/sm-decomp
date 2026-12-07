use core::num;

use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use render::colour_effects::ColourEffectRef;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SubtitleChoice {
    EnglishOnly,
    WithJapanese,
}
