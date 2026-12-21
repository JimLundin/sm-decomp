use render::light::ScreenLight;

use crate::boot::state::{FinishedFrames, PowerOnState};
use crate::cut::CutEnd;

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
pub enum DriverUpload {
    Ended,
    Continuing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PowerOnFrame {
    pub work: CutEnd,
    pub upload: DriverUpload,
}

impl PowerOnFrame {
    #[must_use]
    pub const fn without_upload_end(work: CutEnd) -> Self {
        Self {
            work,
            upload: DriverUpload::Continuing,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    PowerOn(PowerOnState),
    TitleBegins {
        screen: ScreenLight,
        frames: FinishedFrames,
    },
}
