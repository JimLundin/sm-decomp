use serde::{Deserialize, Serialize};

/// The old room's actors a room load lets go: all of them at once.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Clearing {
    Whole,
}
