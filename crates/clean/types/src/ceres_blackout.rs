use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FinishedPasses(pub u16);

impl FinishedPasses {
    #[must_use]
    pub const fn counted_up(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}
