use crate::spritemap::Spritemap;
use core::num::NonZeroU16;

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub hold: NonZeroU16,
    pub sprites: Spritemap,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ShaftBurst {
    pub smoke: [Picture; 4],
    pub small_explosion: [Picture; 6],
}
