//! Which update weapons-projectiles runs on a frame (weapons-projectiles): the cannon and its
//! shots, or the shots only.

use serde::{Deserialize, Serialize};

/// Spec: weapons-projectiles' `ShotSpacing`. Cannon inactivity does not freeze existing shots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UpdateMode {
    /// Update cannon before shots.
    CannonAndShots,
    /// Leave cannon unchanged and update existing shots.
    ShotsOnly,
}
