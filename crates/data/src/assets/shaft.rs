use super::art::TileSheet;
use actors::shaft::look::FigureId;
use render::sprite::SpriteColourRow;

pub const OVERLAY_COLOUR_ROW: SpriteColourRow = SpriteColourRow::of::<7>();
pub const ROTATION_SAMPLES: usize = 69;
pub const OVERLAY_TILES: usize = 32;
pub const EFFECT_CELLS: usize = 1056;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlatformTile(pub u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RotationSample {
    pub hold: u16,
    pub cross: i16,
    pub diagonal: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Shaft {
    pub overlay: TileSheet,
    pub overlays: [(FigureId, crate::spritemap::SpriteFigure); 2],
    pub overlay_radius: u16,
    pub platform: [[PlatformTile; 4]; 2],
    #[serde(with = "serde_big_array::BigArray")]
    pub rotation: [RotationSample; ROTATION_SAMPLES],
}
