//! Samus's original pose identity.

use serde::{Deserialize, Serialize};

/// A pose: the index into the pose definitions, the number the original keeps in its pose
/// word, so it goes back out unchanged.
#[derive(
    Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct PoseId(pub u16);
