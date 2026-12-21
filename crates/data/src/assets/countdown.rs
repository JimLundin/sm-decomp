use crate::spritemap::Spritemap;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Figures {
    pub frame: Spritemap,
    pub digits: [Spritemap; 10],
}
