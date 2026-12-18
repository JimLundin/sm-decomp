use crate::spritemap::Spritemap;
use core::num::NonZeroU16;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct Picture {
    pub hold: NonZeroU16,
    pub sprites: Spritemap,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
pub struct ShaftBurst {
    pub smoke: [Picture; 4],
    pub small_explosion: [Picture; 6],
}
