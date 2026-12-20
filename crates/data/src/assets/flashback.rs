use crate::spritemap::Spritemap;
use scenes::flashback::EncounterContent;

#[derive(serde::Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Scene {
    pub programs: EncounterContent,
    pub brain: Vec<Spritemap>,
    pub ring: Vec<Spritemap>,
    pub small_burst: Vec<Spritemap>,
    pub large_burst: Vec<Spritemap>,
}
