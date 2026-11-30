use core::num::NonZeroU16;

pub use types::playback::{PadAction, PadSample};

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct PadHold {
    pub turns: NonZeroU16,
    pub sample: PadSample,
}

#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct ScenePad {
    pub battle: Vec<PadHold>,
    pub approach: Vec<PadHold>,
    pub watch: Vec<PadHold>,
}
