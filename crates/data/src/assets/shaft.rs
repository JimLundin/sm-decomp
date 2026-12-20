use super::art::TileSheet;
use actors::shaft::look::FigureId;
use render::sprite::SpriteColourRow;

pub const OVERLAY_COLOUR_ROW: SpriteColourRow = SpriteColourRow::of::<7>();
pub const ROTATION_SAMPLES: usize = 69;

/// A platform tile index in the address range selected by the destination cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PlatformTile(pub u8);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct RotationSample {
    pub hold: u16,
    pub cross: i16,
    pub diagonal: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Shaft {
    pub overlay: TileSheet,
    pub overlays: [(FigureId, crate::spritemap::SpriteFigure); 2],
    pub overlay_radius: u16,
    pub platform: [[PlatformTile; 4]; 2],
    #[serde(serialize_with = "serialize_array")]
    pub rotation: [RotationSample; ROTATION_SAMPLES],
}

fn serialize_array<T: serde::Serialize, S: serde::Serializer, const N: usize>(
    values: &[T; N],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(values.as_slice(), serializer)
}
