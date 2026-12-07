mod fade;
mod frame;
mod power_on;
mod rules;
mod state;

pub use crate::cut::CutEnd;
pub use frame::{DriverUpload, Outcome, PowerOnFrame};
pub use power_on::step;
pub use rules::Rules;
pub use state::{FinishedFrames, LogoHoldFrames, PowerOnStage, PowerOnState};
pub use types::light::{Level, Levels, ScreenLight};
