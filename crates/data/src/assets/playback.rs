use core::num::NonZeroU16;

use scenes::playback::PadSample;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PadHold {
    pub turns: NonZeroU16,
    pub sample: PadSample,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScenePad {
    pub battle: Vec<PadHold>,
    pub approach: Vec<PadHold>,
    pub watch: Vec<PadHold>,
}
