pub const OVERLAY_BYTES: usize = 1024;

pub const OVERLAY_SOURCE: crate::dma::BusAddress = crate::dma::BusAddress {
    bank: 0xB0,
    offset: 0xC400,
};

pub const ROTATION_SAMPLES: usize = 69;

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RotationSample {
    pub hold: u16,
    pub cross: i16,
    pub diagonal: i16,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Shaft {
    #[serde(with = "serde_big_array::BigArray")]
    pub overlay: [u8; OVERLAY_BYTES],
    pub figure: crate::spritemap::Spritemap,
    pub overlay_radius: u16,
    pub platform: [[u8; 4]; 2],
    #[serde(with = "serde_big_array::BigArray")]
    pub rotation: [RotationSample; ROTATION_SAMPLES],
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct VentPictures {
    pub up: [crate::spritemap::Spritemap; Self::FIGURES],
    pub left: [crate::spritemap::Spritemap; Self::FIGURES],
    pub down: [crate::spritemap::Spritemap; Self::FIGURES],
    pub right: [crate::spritemap::Spritemap; Self::FIGURES],
}

impl VentPictures {
    pub const FIGURES: usize = 7;
}
