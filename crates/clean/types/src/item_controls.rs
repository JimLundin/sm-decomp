//! Whether her item controls run on a turn (samus-intro-turns): the decision alone. What they
//! answer when they run (whether she can switch, the selection before and after) is
//! interface-hud's.

use serde::{Deserialize, Serialize};

/// Spec: samus-intro-turns' `FinishIntroControlTurn`. Whether a turn runs her item controls or
/// skips them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ItemControls {
    /// The turn runs her item controls.
    Ran,
    /// The turn skips her item controls.
    Skipped,
}
