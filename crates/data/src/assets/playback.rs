pub use scenes::playback::PadHold;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ScenePad {
    pub battle: Vec<PadHold>,
    pub approach: Vec<PadHold>,
    pub watch: Vec<PadHold>,
}
