use render::sprite::SpriteColourRow;

pub const OVERLAY_COLOUR_ROW: SpriteColourRow = SpriteColourRow::of::<7>();
pub const OVERLAY_BYTES: usize = 1024;

pub const OVERLAY_SOURCE: crate::dma::BusAddress = crate::dma::BusAddress {
    bank: 0xB0,
    offset: 0xC400,
};

pub const ROTATION_SAMPLES: usize = 69;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct RotationSample {
    pub hold: u16,
    pub cross: i16,
    pub diagonal: i16,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Shaft {
    #[serde(serialize_with = "serialize_array")]
    pub overlay: [u8; OVERLAY_BYTES],
    pub figure: crate::spritemap::Spritemap,
    pub overlay_radius: u16,
    pub platform: [[u8; 4]; 2],
    #[serde(serialize_with = "serialize_array")]
    pub rotation: [RotationSample; ROTATION_SAMPLES],
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct VentPictures {
    pub up: [crate::spritemap::Spritemap; Self::FIGURES],
    pub left: [crate::spritemap::Spritemap; Self::FIGURES],
    pub down: [crate::spritemap::Spritemap; Self::FIGURES],
    pub right: [crate::spritemap::Spritemap; Self::FIGURES],
}

impl VentPictures {
    pub const FIGURES: usize = 7;
}

fn serialize_array<T: serde::Serialize, S: serde::Serializer, const N: usize>(
    values: &[T; N],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serde::Serialize::serialize(values.as_slice(), serializer)
}
