use serde::{Deserialize, Serialize};

#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct PoseId(pub u16);

impl PoseId {
    #[must_use]
    pub const fn index(self) -> usize {
        types::bounded::word_index(self.0)
    }
}
